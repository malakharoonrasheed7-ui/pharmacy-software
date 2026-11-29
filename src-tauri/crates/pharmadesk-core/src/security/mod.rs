use std::collections::HashSet;
use std::sync::Mutex;

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use rand_core::OsRng;
use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::error::{CoreError, CoreResult};

pub fn hash_password(plain: &str) -> CoreResult<String> {
    if plain.len() < 8 {
        return Err(CoreError::Validation(
            "Password must be at least 8 characters long".to_string(),
        ));
    }
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    argon2
        .hash_password(plain.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| CoreError::Internal(format!("Password hash error: {e}")))
}

pub fn verify_password(plain: &str, hash_str: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash_str) else {
        return false;
    };
    Argon2::default()
        .verify_password(plain.as_bytes(), &parsed)
        .is_ok()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionUser {
    pub user_id: String,
    pub branch_id: String,
    pub username: String,
    pub full_name: String,
    pub roles: Vec<String>,
    pub permissions: Vec<String>,
    pub is_locked: bool,
    pub logged_in_at: String,
}

#[derive(Debug, Clone)]
pub struct ActiveSession {
    pub user_id: String,
    pub branch_id: String,
    pub username: String,
    pub full_name: String,
    pub roles: Vec<String>,
    pub permissions: HashSet<String>,
    pub is_locked: bool,
    pub logged_in_at: DateTime<Utc>,
    pub last_activity_at: DateTime<Utc>,
}

impl ActiveSession {
    pub fn has_permission(&self, perm: &str) -> bool {
        self.permissions.contains(perm)
    }

    pub fn to_dto(&self) -> SessionUser {
        let mut perms: Vec<String> = self.permissions.iter().cloned().collect();
        perms.sort();
        SessionUser {
            user_id: self.user_id.clone(),
            branch_id: self.branch_id.clone(),
            username: self.username.clone(),
            full_name: self.full_name.clone(),
            roles: self.roles.clone(),
            permissions: perms,
            is_locked: self.is_locked,
            logged_in_at: self.logged_in_at.to_rfc3339(),
        }
    }
}

pub struct SessionManager {
    inner: Mutex<Option<ActiveSession>>,
}

impl Default for SessionManager {
    fn default() -> Self {
        Self {
            inner: Mutex::new(None),
        }
    }
}

impl SessionManager {
    pub fn set(&self, session: ActiveSession) -> CoreResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| CoreError::Internal("Session mutex poisoned".to_string()))?;
        *guard = Some(session);
        Ok(())
    }

    pub fn clear(&self) -> CoreResult<Option<ActiveSession>> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| CoreError::Internal("Session mutex poisoned".to_string()))?;
        Ok(guard.take())
    }

    pub fn current(&self) -> CoreResult<Option<SessionUser>> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| CoreError::Internal("Session mutex poisoned".to_string()))?;
        Ok(guard.as_ref().map(ActiveSession::to_dto))
    }

    pub fn lock_session(&self) -> CoreResult<SessionUser> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| CoreError::Internal("Session mutex poisoned".to_string()))?;
        let session = guard.as_mut().ok_or(CoreError::Unauthenticated)?;
        session.is_locked = true;
        Ok(session.to_dto())
    }

    pub fn unlock_session(&self) -> CoreResult<SessionUser> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| CoreError::Internal("Session mutex poisoned".to_string()))?;
        let session = guard.as_mut().ok_or(CoreError::Unauthenticated)?;
        session.is_locked = false;
        session.last_activity_at = Utc::now();
        Ok(session.to_dto())
    }

    pub fn require_permission(&self, perm: &str) -> CoreResult<ActiveSession> {
        self.require_any_permission(&[perm])
    }

    pub fn require_any_permission(&self, perms: &[&str]) -> CoreResult<ActiveSession> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| CoreError::Internal("Session mutex poisoned".to_string()))?;
        let session = guard.as_mut().ok_or(CoreError::Unauthenticated)?;
        if session.is_locked {
            return Err(CoreError::SessionLocked);
        }
        if !perms.iter().any(|p| session.permissions.contains(*p)) {
            return Err(CoreError::PermissionDenied(
                perms.first().copied().unwrap_or("unknown").to_string(),
            ));
        }
        session.last_activity_at = Utc::now();
        Ok(session.clone())
    }

    pub fn require_authenticated(&self) -> CoreResult<ActiveSession> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| CoreError::Internal("Session mutex poisoned".to_string()))?;
        let session = guard.as_mut().ok_or(CoreError::Unauthenticated)?;
        if session.is_locked {
            return Err(CoreError::SessionLocked);
        }
        session.last_activity_at = Utc::now();
        Ok(session.clone())
    }
}
