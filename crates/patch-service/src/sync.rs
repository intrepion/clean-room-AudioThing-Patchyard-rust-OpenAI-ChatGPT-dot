//! A pure sync proposal. Never writes either copy and never guesses a merge.
use crate::{
    document::validate,
    store::{Store, StoreError, valid_id},
};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    InSync,
    Push,
    Pull,
    Conflict,
}
impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Self::InSync => "in_sync",
            Self::Push => "push",
            Self::Pull => "pull",
            Self::Conflict => "conflict",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    pub action: Action,
    pub remote_revision: u64,
}
pub fn plan(store: &dyn Store, id: &str, base: u64, local: &str) -> Result<Plan, StoreError> {
    valid_id(id)?;
    validate(local).map_err(StoreError::Invalid)?;
    let remote = match store.get(id) {
        Ok(r) => r,
        Err(StoreError::NotFound) => {
            return Ok(Plan {
                action: if base == 0 {
                    Action::Push
                } else {
                    Action::Conflict
                },
                remote_revision: 0,
            });
        }
        Err(e) => return Err(e),
    };
    let revision = remote.revision;
    let action = if base > revision {
        Action::Conflict
    } else if remote.document == local {
        Action::InSync
    } else if base == 0 {
        Action::Conflict
    } else if base == revision {
        Action::Push
    } else {
        match store.get_version(id, base) {
            Ok(previous) if previous.document == local => Action::Pull,
            Ok(previous) if previous.document == remote.document => Action::Push,
            Ok(_) | Err(StoreError::NotFound) => Action::Conflict,
            Err(e) => return Err(e),
        }
    };
    Ok(Plan {
        action,
        remote_revision: revision,
    })
}
