use crate::*;
use serde::{
  Deserialize, Deserializer, Serialize,
  de::{MapAccess, Visitor, value::MapAccessDeserializer},
};
use std::fmt;

#[derive(
  Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize,
)]
pub struct Link {
  pub relation: Relation,
  pub log_event_id: LogEventId,
}

// A derived struct deserializer also accepts a sequence.
// Only the object form is legal in refs.
impl<'de> Deserialize<'de> for Link {
  fn deserialize<D: Deserializer<'de>>(
    d: D,
  ) -> Result<Self, D::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Fields {
      relation: Relation,
      log_event_id: LogEventId,
    }
    struct Object;
    impl<'de> Visitor<'de> for Object {
      type Value = Link;
      fn expecting(
        &self,
        f: &mut fmt::Formatter<'_>,
      ) -> fmt::Result {
        f.write_str("reference object")
      }
      fn visit_map<A: MapAccess<'de>>(
        self,
        map: A,
      ) -> Result<Link, A::Error> {
        let item =
          Fields::deserialize(MapAccessDeserializer::new(map))?;
        Ok(Link {
          relation: item.relation,
          log_event_id: item.log_event_id,
        })
      }
    }
    d.deserialize_map(Object)
  }
}

// Missing => None. Explicit null fails as the underlying type.
fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
  d: D,
) -> Result<Option<T>, D::Error> {
  T::deserialize(d).map(Some)
}

macro_rules! record {
  ($($field:ident:$ty:ty,)+) => {
    /// A v1 record for reading, validation and projection.
    /// Not an emission capability.
    #[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Record {
      pub schema_version:u8,
      pub timestamp:Timestamp,
      pub service:Service,
      pub level:Level,
      pub category:Category,
      pub projection:Projection,
      pub event:Event,
      pub log_event_id:LogEventId,
      pub trace_id:TraceId,
      pub span_id:SpanId,
      $(
        #[serde(default,deserialize_with="present",skip_serializing_if="Option::is_none")]
        pub $field: Option<$ty>,
      )+
    }

    impl Record {
      pub fn new(
        timestamp: Timestamp,
        service: Service,
        level: Level,
        event: Event,
        log_event_id: LogEventId,
        trace_id: TraceId,
        span_id: SpanId,
      ) -> Self {
        Self {
          schema_version:SCHEMA_VERSION,
          timestamp,service,level,category:event.category(service),
          projection:Projection::Full,
          event,log_event_id,trace_id,span_id,
          $($field:None,)+
        }
      }
    }
  };
}

record! {
  parent_span_id:SpanId,
  connection_id:ConnectionId,
  refs:Vec<Link>,
  outcome:Outcome,
  operation:Operation,
  stage:Stage,
  code:Code,
  method:Method,
  route:Route,
  status:u16,
  driver:Driver,
  duration_ms:u64,
  count:u32,
  attempt:u16,
  actor_hash:ActorHash,
  key_id:KeyId,
  previous_key_id:KeyId,
  next_key_id:KeyId,
  reason:Reason,
}

fn require(condition: bool) -> Result<(), Invalid> {
  condition.then_some(()).ok_or(Invalid::Fields)
}

impl Record {
  /// Includes exactly one trailing LF. Never returns parser text.
  pub fn from_line(line: &[u8]) -> Result<Self, Invalid> {
    if line.len() > MAX_LINE {
      return Err(Invalid::Size);
    }
    let bytes =
      line.strip_suffix(b"\n").ok_or(Invalid::Framing)?;
    if bytes.iter().any(|b| matches!(b, b'\r' | b'\n'))
      || bytes.iter().find(|b| !matches!(b, b' ' | b'\t'))
        != Some(&b'{')
    {
      return Err(Invalid::Framing);
    }
    std::str::from_utf8(bytes)
      .map_err(|_| Invalid::Encoding)?;
    let decoded: Self =
      serde_json::from_slice(bytes).map_err(|_| {
        // Unknown versions may have new fields. Distinguish
        // them without ever materializing a raw map.
        #[derive(Deserialize)]
        struct Version {
          schema_version: u64,
        }
        match serde_json::from_slice::<Version>(bytes) {
          Ok(v)
            if v.schema_version
              != u64::from(SCHEMA_VERSION) =>
          {
            Invalid::Version
          }
          _ => Invalid::Json,
        }
      })?;
    decoded.validate()?;
    Ok(decoded)
  }

  pub fn to_line(&self) -> Result<Vec<u8>, Invalid> {
    self.validate()?;
    let mut bytes =
      serde_json::to_vec(self).map_err(|_| Invalid::Json)?;
    if bytes.len() >= MAX_LINE {
      return Err(Invalid::Size);
    }
    bytes.push(b'\n');
    Ok(bytes)
  }

  pub fn file_name(&self) -> &'static str {
    match self.projection {
      Projection::Error => "error.log",
      Projection::Full => self.category.file_name(),
    }
  }

  pub fn check_source(
    &self,
    service: Service,
    file: &str,
  ) -> Result<(), Invalid> {
    if self.service != service || self.file_name() != file {
      return Err(Invalid::Source);
    }
    Ok(())
  }

  pub fn without_actor(mut self) -> Self {
    self.actor_hash = None;
    self.key_id = None;
    self
  }

  fn header(&self) -> Self {
    Self::new(
      self.timestamp,
      self.service,
      self.level,
      self.event,
      self.log_event_id,
      self.trace_id,
      self.span_id,
    )
  }

  fn projects(&self) -> bool {
    self.level == Level::Error
      && (self.service == Service::Authority
        || !self.category.is_audit())
  }

  // Construct from a closed list; adding optional fields
  // to the full record does not broaden the projection.
  fn projected(&self) -> Self {
    let mut row = self.header();
    row.projection = Projection::Error;
    row.parent_span_id = self.parent_span_id;
    row.outcome = self.outcome;
    row.code = self.code;
    row
  }

  pub fn summary(&self) -> Option<Self> {
    (self.projection == Projection::Full && self.projects())
      .then(|| self.projected())
  }

  pub fn validate(&self) -> Result<(), Invalid> {
    use Event::*;
    if self.schema_version != SCHEMA_VERSION {
      return Err(Invalid::Version);
    }
    if self.category != self.event.category(self.service) {
      return Err(Invalid::Source);
    }
    if self.parent_span_id == Some(self.span_id) {
      return Err(Invalid::Reference);
    }
    let auth = self.service == Service::Authority;
    match self.event {
      DbPool | KeyRotation | AuditLookup => require(auth)?,
      ClientTls | UpstreamRequest | UpstreamBody => {
        require(!auth)?
      }
      _ => {}
    }
    if self.level <= Level::Warn
      || self.outcome == Some(Outcome::Failure)
    {
      require(self.code.is_some())?;
    }
    if matches!(
      self.event,
      AccountOperation | SecurityOperation | AuditLookup
    ) {
      require(self.outcome.is_some())?;
    }
    if self.projection == Projection::Error {
      return require(
        self.projects() && *self == self.projected(),
      );
    }
    if let Some(links) = &self.refs
      && (!(1..=MAX_REFS).contains(&links.len())
        || links.iter().enumerate().any(|(i, l)| {
          l.log_event_id == self.log_event_id
            || links[..i].contains(l)
        }))
    {
      return Err(Invalid::Reference);
    }
    require(
      self.duration_ms.is_none_or(|n| n <= MAX_DURATION_MS)
        && self.attempt != Some(0)
        && self.status.is_none_or(|n| (100..=599).contains(&n)),
    )?;
    let http = matches!(
      self.event,
      HttpResponse | HttpBody | UpstreamRequest | UpstreamBody
    );
    require(
      http
        || (self.method.is_none()
          && self.route.is_none()
          && self.status.is_none()),
    )?;
    if self.connection_id.is_some() {
      require(
        http
          || matches!(
            self.event,
            ClientTls | ConnectionTls | ConnectionClose
          ),
      )?;
    }
    require(
      self.driver.is_some() == (self.category == Category::Db),
    )?;
    require(auth || self.driver != Some(Driver::Postgresql))?;
    require(
      self.actor_hash.is_some() == self.key_id.is_some(),
    )?;
    if self.actor_hash.is_some() {
      require(
        auth
          && matches!(
            self.outcome,
            Some(Outcome::Success | Outcome::Failure)
          )
          && self
            .operation
            .is_some_and(Operation::allows_actor),
      )?;
    }
    if self.event != KeyRotation {
      require(
        self.reason.is_none()
          && self.previous_key_id.is_none()
          && self.next_key_id.is_none(),
      )?;
    }
    if let Some(op) = self.operation {
      require(match self.category {
        Category::Db => op.is_db(),
        Category::UserImportantOps => op.is_account(),
        Category::UserSecurityOps => {
          self.event == SecurityOperation && op.is_security()
        }
        _ => {
          !op.is_account() && !op.is_db() && !op.is_security()
        }
      })?;
      if op.is_recovery_entry()
        || op == Operation::AuthRecoverySummary
      {
        return self.validate_recovery(op);
      }
    }
    match self.event {
      HttpResponse => require(
        self.method.is_some()
          && self.route.is_some()
          && self.status.is_some()
          && self.duration_ms.is_some(),
      ),
      DbPool => {
        require(self.driver == Some(Driver::Postgresql))
      }
      DbOperation => require(
        self.operation.is_some() && self.duration_ms.is_some(),
      ),
      AccountOperation | SecurityOperation => {
        require(self.operation.is_some())
      }
      ResourceOperation => require(
        self.outcome.is_some()
          && self.operation.is_some_and(Operation::is_resource),
      ),
      AuditLookup => match self.stage {
        Some(Stage::Start) => {
          require(self.outcome == Some(Outcome::Unknown))
        }
        Some(Stage::Stop) => require(
          self.outcome != Some(Outcome::Success)
            || self.count.is_some(),
        ),
        _ => Err(Invalid::Fields),
      },
      KeyRotation => require(
        self.reason.is_some()
          && self.previous_key_id.is_none()
            == (self.reason == Some(Reason::Initial))
          && matches!(
            self.outcome,
            Some(Outcome::Success | Outcome::Failure)
          )
          && self.next_key_id.is_some()
            == (self.outcome == Some(Outcome::Success))
          && (self.next_key_id.is_none()
            || self.previous_key_id != self.next_key_id),
      ),
      _ => Ok(()),
    }
  }

  fn validate_recovery(
    &self,
    op: Operation,
  ) -> Result<(), Invalid> {
    let mut expected = self.header();
    expected.operation = Some(op);
    if op.is_recovery_entry() {
      expected.level = Level::Info;
      expected.stage = Some(Stage::Start);
      expected.outcome = Some(Outcome::Unknown);
    } else {
      require(self.event == Event::JobRun)?;
      expected.outcome = self.outcome;
      expected.code = self.code;
    }
    require(*self == expected)
  }
}
