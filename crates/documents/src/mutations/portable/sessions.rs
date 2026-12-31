use super::*;
use std::{
  sync::Mutex,
  time::{Duration, Instant},
};
use tokio::sync::Mutex as AsyncMutex;

const TTL: Duration = Duration::from_secs(30 * 60);
const MAX_SESSIONS: usize = 32;
const PER_OWNER: usize = 6;

pub(super) struct Download {
  pub file: File,
  pub disposition: String,
  pub size: u64,
}
// A cancelled preview can leave its blocking reader running. Serialise
// file seeks inside that task, independently of the async session lock.
pub(super) type UploadFile = Arc<Mutex<File>>;
pub(super) struct Upload {
  pub file: UploadFile,
  pub plan: Option<apply::Plan>,
  pub closed: bool,
}

enum Data {
  Download(Download),
  Upload(Arc<AsyncMutex<Upload>>),
}

struct Slot {
  owner: Uuid,
  deadline: Instant,
  data: Data,
}

#[derive(Default)]
pub(super) struct Sessions(Mutex<BTreeMap<Uuid, Slot>>);

impl Sessions {
  fn add(
    self: &Arc<Self>,
    owner: Uuid,
    data: Data,
  ) -> Result<Uuid> {
    let id = Uuid::now_v7();
    let mut sessions = self.0.lock().unwrap();
    if sessions.len() >= MAX_SESSIONS
      || sessions.values().filter(|s| s.owner == owner).count()
        >= PER_OWNER
    {
      return Err(BUSY);
    }
    sessions.insert(
      id,
      Slot {
        owner,
        deadline: Instant::now() + TTL,
        data,
      },
    );
    let pool = Arc::downgrade(self);
    tokio::spawn(async move {
      tokio::time::sleep(TTL).await;
      if let Some(pool) = pool.upgrade() {
        observe::independent(async move {
          if pool.remove(owner, id) {
            observe::resource(
              Operation::DocumentTransfer,
              Stage::Expired,
              Level::Debug,
              Outcome::Success,
              None,
            );
          }
        })
        .await;
      }
    });
    Ok(id)
  }
  pub fn put_download(
    self: &Arc<Self>,
    owner: Uuid,
    download: Download,
  ) -> Result<Uuid> {
    self.add(owner, Data::Download(download))
  }
  pub fn put_upload(
    self: &Arc<Self>,
    owner: Uuid,
    file: UploadFile,
  ) -> Result<Uuid> {
    let upload = Upload {
      file,
      plan: None,
      closed: false,
    };
    self.add(
      owner,
      Data::Upload(Arc::new(AsyncMutex::new(upload))),
    )
  }
  pub fn upload(
    &self,
    owner: Uuid,
    id: Uuid,
  ) -> Result<Arc<AsyncMutex<Upload>>> {
    let slots = self.0.lock().unwrap();
    let slot = slots
      .get(&id)
      .filter(|s| {
        s.owner == owner && s.deadline > Instant::now()
      })
      .ok_or(MISSING)?;
    match &slot.data {
      Data::Upload(v) => Ok(Arc::clone(v)),
      _ => Err(MISSING),
    }
  }
  // Check ownership and expiry under the same lock for HEAD and GET.
  // Only the request for the body removes the ticket and takes the file.
  pub fn download(
    &self,
    owner: Uuid,
    id: Uuid,
    head_only: bool,
  ) -> Result<(String, u64, Option<File>)> {
    let mut slots = self.0.lock().unwrap();
    let slot = slots
      .get(&id)
      .filter(|s| {
        s.owner == owner && s.deadline > Instant::now()
      })
      .ok_or(MISSING)?;
    let Data::Download(download) = &slot.data else {
      return Err(MISSING);
    };
    if head_only {
      return Ok((
        download.disposition.clone(),
        download.size,
        None,
      ));
    }
    match slots.remove(&id).unwrap().data {
      Data::Download(v) => {
        Ok((v.disposition, v.size, Some(v.file)))
      }
      _ => unreachable!(),
    }
  }
  pub fn remove(&self, owner: Uuid, id: Uuid) -> bool {
    let mut slots = self.0.lock().unwrap();
    if slots.get(&id).is_some_and(|s| s.owner == owner) {
      slots.remove(&id);
      return true;
    }
    false
  }
}
