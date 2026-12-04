//! Authorization rules shared by application services. Pure functions; unit-tested.
use uuid::Uuid;

use super::model::{Principal, Role};
use crate::error::AppError;

fn forbidden() -> AppError {
    AppError::Forbidden("دسترسی لازم برای این عملیات را ندارید".into())
}

pub fn require_any_role(actor: &Principal, roles: &[Role]) -> Result<(), AppError> {
    if roles.iter().any(|r| actor.has_role(*r)) {
        Ok(())
    } else {
        Err(forbidden())
    }
}

pub fn require_admin(actor: &Principal) -> Result<(), AppError> {
    require_any_role(actor, &[Role::Admin])
}

/// A seller may manage only the seller accounts they are a member of; admins may manage any.
pub fn require_seller_access(actor: &Principal, seller_id: Uuid) -> Result<(), AppError> {
    if actor.is_admin() || actor.acts_for_seller(seller_id) {
        Ok(())
    } else {
        Err(forbidden())
    }
}

/// Resource ownership. Non-owners get 404, not 403, so resource ids cannot be probed.
pub fn require_owner_or_admin(actor: &Principal, owner: Option<Uuid>, not_found: &str) -> Result<(), AppError> {
    if actor.is_admin() || owner == Some(actor.user_id) {
        Ok(())
    } else {
        Err(AppError::NotFound(not_found.into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(roles: &[Role], sellers: &[Uuid]) -> Principal {
        Principal { user_id: Uuid::new_v4(), roles: roles.to_vec(), seller_ids: sellers.to_vec(), amr: vec![], session_id: Uuid::new_v4() }
    }

    #[test]
    fn seller_access_is_scoped_to_memberships() {
        let mine = Uuid::new_v4();
        let seller = p(&[Role::Buyer, Role::Seller], &[mine]);
        assert!(require_seller_access(&seller, mine).is_ok());
        assert!(matches!(require_seller_access(&seller, Uuid::new_v4()), Err(AppError::Forbidden(_))));
        // A membership without the seller role (role revoked) grants nothing.
        assert!(require_seller_access(&p(&[Role::Buyer], &[mine]), mine).is_err());
        assert!(require_seller_access(&p(&[Role::Admin], &[]), mine).is_ok());
    }

    #[test]
    fn ownership_hides_foreign_resources() {
        let buyer = p(&[Role::Buyer], &[]);
        assert!(require_owner_or_admin(&buyer, Some(buyer.user_id), "x").is_ok());
        assert!(matches!(require_owner_or_admin(&buyer, Some(Uuid::new_v4()), "x"), Err(AppError::NotFound(_))));
        assert!(matches!(require_owner_or_admin(&buyer, None, "x"), Err(AppError::NotFound(_))));
        assert!(require_owner_or_admin(&p(&[Role::Admin], &[]), None, "x").is_ok());
    }
}
