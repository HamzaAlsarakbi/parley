use parley_core::WatchDispatchEvent;
use serde::Serialize;
use tokio::sync::broadcast;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BusEvent {
    GroupPost {
        user_id: String,
        id: i64,
    },
    GroupMembershipRevoked {
        user_id: String,
    },
    AuthRevoked {
        user_id: String,
    },
    Dashboard {
        user_id: String,
        event_name: String,
        payload: serde_json::Value,
    },
    WatchDispatch {
        user_id: String,
        dispatch: WatchDispatchEvent,
    },
    GrantRevoked {
        grantee_id: String,
    },
    ParleyActivity {
        parley_id: String,
        user_id: String,
        seq: i64,
    },
}

pub struct EventHub {
    tx: broadcast::Sender<BusEvent>,
}

impl Default for EventHub {
    fn default() -> Self {
        Self::new()
    }
}

impl EventHub {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(512);
        Self { tx }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<BusEvent> {
        self.tx.subscribe()
    }

    pub fn publish_group(&self, user_id: String, id: i64) {
        let _ = self.tx.send(BusEvent::GroupPost { user_id, id });
    }

    pub fn publish_group_membership_revoked(&self, user_id: &str) {
        let _ = self.tx.send(BusEvent::GroupMembershipRevoked {
            user_id: user_id.to_string(),
        });
    }

    pub fn publish_auth_revoked(&self, user_id: &str) {
        let _ = self.tx.send(BusEvent::AuthRevoked {
            user_id: user_id.to_string(),
        });
    }

    pub fn publish_dashboard(&self, user_id: &str, event_name: &str, payload: serde_json::Value) {
        let _ = self.tx.send(BusEvent::Dashboard {
            user_id: user_id.to_string(),
            event_name: event_name.to_string(),
            payload,
        });
    }

    pub fn publish_watch(&self, user_id: &str, dispatch: WatchDispatchEvent) {
        let _ = self.tx.send(BusEvent::WatchDispatch {
            user_id: user_id.to_string(),
            dispatch,
        });
    }

    pub fn publish_grant_revoked(&self, grantee_id: &str) {
        let _ = self.tx.send(BusEvent::GrantRevoked {
            grantee_id: grantee_id.to_string(),
        });
    }

    pub fn publish_parley_activity(&self, parley_id: &str, user_id: &str, seq: i64) {
        let _ = self.tx.send(BusEvent::ParleyActivity {
            parley_id: parley_id.to_string(),
            user_id: user_id.to_string(),
            seq,
        });
    }
}
