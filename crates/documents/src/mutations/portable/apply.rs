use super::*;

pub(super) struct Plan {
  pub id: Uuid,
  pub generations: Generations,
  pub batch: Batch,
  pub assets: AssetPlan,
  pub used: BTreeSet<Uuid>,
  pub entry: Entry,
  pub events: Vec<DocumentEvent>,
  pub _memory: tokio::sync::OwnedSemaphorePermit,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Apply {
  plan_id: Uuid,
  request_id: Uuid,
}

#[derive(Serialize, Deserialize)]
struct Receipt {
  upload: Uuid,
  plan_id: Uuid,
  result: Applied,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Applied {
  entry: Entry,
  count: usize,
  changed: Vec<String>,
}

async fn replay(
  state: &Service,
  path: &str,
  id: Uuid,
  args: &Apply,
) -> Result<Option<Receipt>> {
  let Some(data) = state.store.get(path).await? else {
    return Ok(None);
  };
  let receipt: Receipt = decode(&data)?;
  if receipt.upload != id || receipt.plan_id != args.plan_id {
    return Err(STALE);
  }
  Ok(Some(receipt))
}

pub(super) async fn apply(
  owner: Owner,
  State(state): State<Arc<Service>>,
  Path(id): Path<Uuid>,
  Json(args): Json<Apply>,
) -> Result<Json<Applied>> {
  // Complete publication or recovery even if the browser disconnects.
  tokio::spawn(LogContext::bind(async move {
    let mut uncertain = false;
    let result =
      commit(state, owner.key, id, args, &mut uncertain).await;
    match &result {
      Ok((_, stage)) => {
        observe::success(Operation::DocumentImport, *stage)
      }
      Err(_) if uncertain => observe::resource(
        Operation::DocumentImport,
        Stage::Commit,
        Level::Error,
        Outcome::Unknown,
        Some(Code::DbResultUnknown),
      ),
      Err(error) => {
        observe::rejected(
          Operation::DocumentImport,
          Stage::Verify,
          error.0,
        )
        .await
      }
    }
    result.map(|(receipt, _)| Json(receipt.result))
  }))
  .await
  .context("join document upload")?
}

async fn commit(
  state: Arc<Service>,
  owner: Uuid,
  id: Uuid,
  args: Apply,
  uncertain: &mut bool,
) -> Result<(Receipt, Stage)> {
  let namespace = Namespace::Owner(owner);
  let path =
    namespace.receipt(&format!("transfer/{}", args.request_id));
  let handle = state.sessions.upload(owner, id);
  if let Some(saved) = replay(&state, &path, id, &args).await? {
    return Ok((saved, Stage::Reused));
  }
  let handle = handle?;
  let mut slot = handle.lock().await;
  if slot.closed {
    return replay(&state, &path, id, &args)
      .await?
      .map(|receipt| (receipt, Stage::Reused))
      .ok_or(MISSING);
  }
  state.sessions.upload(owner, id)?;
  if !slot.plan.as_ref().is_some_and(|p| p.id == args.plan_id) {
    return Err(STALE);
  }
  let _job = state.jobs.try_acquire().map_err(|_| BUSY)?;
  let mut plan = slot.plan.take().ok_or(STALE)?;
  if Generations::load(&state.store, owner).await?
    != plan.generations
  {
    return Err(STALE);
  }
  let receipt = Receipt {
    upload: id,
    plan_id: args.plan_id,
    result: Applied {
      entry: plan.entry,
      count: plan.events.len(),
      changed: plan
        .events
        .iter()
        .map(|e| e.document.clone())
        .collect(),
    },
  };
  for mut event in plan.events {
    event.request_id = args.request_id.to_string();
    state.hooks.enqueue(&mut plan.batch, &event)?;
  }
  if receipt.result.count > 0 {
    advance(&mut plan.batch, namespace);
  }
  plan.batch.checks.push((path.clone(), None));
  plan
    .batch
    .writes
    .push((path.clone(), Some(encode(&receipt)?)));
  let staged = state
    .images
    .stage_assets(
      owner,
      &plan.assets,
      &plan.used,
      &mut plan.batch,
    )
    .await?;
  let saved = state.store.commit(plan.batch).await;
  if !matches!(saved, Ok(true)) {
    *uncertain = saved.is_err();
    // Cancellation uses the exact pending job as a condition. Published
    // originals cannot be removed even if a successful DB reply was lost.
    state.images.abort_assets(staged).await?;
    if let Some(previous) =
      replay(&state, &path, id, &args).await?
    {
      slot.closed = true;
      state.sessions.remove(owner, id);
      return Ok((previous, Stage::Confirmed));
    }
    saved?;
    return Err(STALE);
  }
  slot.closed = true;
  state.sessions.remove(owner, id);
  Ok((receipt, Stage::Commit))
}
