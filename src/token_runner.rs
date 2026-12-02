use crate::types::{AllowanceEntry, MockTokenState};
use thiserror::Error;

#[derive(Error, Debug, Clone, PartialEq, Eq)]
pub enum TokenError {
    #[error("Missing authorization from account '{0}'")]
    Unauthorized(String),

    #[error("Insufficient balance for account '{account}': requested {requested}, available {available}")]
    InsufficientBalance {
        account: String,
        requested: i128,
        available: i128,
    },

    #[error("Insufficient allowance for spender '{spender}' from '{from}': requested {requested}, allowed {allowed}")]
    InsufficientAllowance {
        spender: String,
        from: String,
        requested: i128,
        allowed: i128,
    },

    #[error("Allowance expired at ledger {expiration}, current ledger {current}")]
    AllowanceExpired { expiration: u32, current: u32 },

    #[error("Negative transfer amount {0} disallowed")]
    NegativeAmount(i128),

    #[error("Supply invariant violation: total supply {expected} does not equal sum of balances {actual}")]
    SupplyInvariantViolation { expected: i128, actual: i128 },

    #[error("Allowance invariant violation: negative allowance for ({from}, {spender}): {amount}")]
    NegativeAllowance {
        from: String,
        spender: String,
        amount: i128,
    },

    #[error(
        "Allowance expiration {expiration} exceeds maximum permitted ledger horizon {max_allowed}"
    )]
    AllowanceExpirationExceeded { expiration: u32, max_allowed: u32 },
}

pub struct TokenRunner;

impl TokenRunner {
    pub fn validate_allowance_ttl(
        expiration: u32,
        current_ledger: u32,
        max_duration_ledgers: u32,
    ) -> Result<(), TokenError> {
        let max_allowed = current_ledger.saturating_add(max_duration_ledgers);
        if expiration > max_allowed {
            return Err(TokenError::AllowanceExpirationExceeded {
                expiration,
                max_allowed,
            });
        }
        Ok(())
    }

    pub fn verify_zero_transfer_conservation(initial_balance: i128, final_balance: i128) -> bool {
        initial_balance == final_balance
    }
    pub fn transfer(
        state: &mut MockTokenState,
        from: &str,
        to: &str,
        amount: i128,
        authorized: bool,
    ) -> Result<(), TokenError> {
        if amount < 0 {
            return Err(TokenError::NegativeAmount(amount));
        }
        if !authorized {
            return Err(TokenError::Unauthorized(from.to_string()));
        }

        let from_bal = state.balances.get(from).copied().unwrap_or(0);
        if from_bal < amount {
            return Err(TokenError::InsufficientBalance {
                account: from.to_string(),
                requested: amount,
                available: from_bal,
            });
        }

        *state.balances.entry(from.to_string()).or_insert(0) -= amount;
        *state.balances.entry(to.to_string()).or_insert(0) += amount;
        state.emitted_events.push(crate::events::EmittedTokenEvent {
            ledger: state.current_ledger,
            event: crate::events::TokenEventType::Transfer {
                from: from.to_string(),
                to: to.to_string(),
                amount,
            },
        });
        Ok(())
    }

    pub fn approve(
        state: &mut MockTokenState,
        from: &str,
        spender: &str,
        amount: i128,
        expiration_ledger: u32,
        authorized: bool,
    ) -> Result<(), TokenError> {
        if !authorized {
            return Err(TokenError::Unauthorized(from.to_string()));
        }

        state.allowances.insert(
            (from.to_string(), spender.to_string()),
            AllowanceEntry {
                from: from.to_string(),
                spender: spender.to_string(),
                amount,
                expiration_ledger,
            },
        );
        state.emitted_events.push(crate::events::EmittedTokenEvent {
            ledger: state.current_ledger,
            event: crate::events::TokenEventType::Approve {
                from: from.to_string(),
                spender: spender.to_string(),
                amount,
                expiration_ledger,
            },
        });
        Ok(())
    }

    pub fn transfer_from(
        state: &mut MockTokenState,
        spender: &str,
        from: &str,
        to: &str,
        amount: i128,
        authorized: bool,
    ) -> Result<(), TokenError> {
        if amount < 0 {
            return Err(TokenError::NegativeAmount(amount));
        }
        if !authorized {
            return Err(TokenError::Unauthorized(spender.to_string()));
        }

        let key = (from.to_string(), spender.to_string());
        let allowance = state.allowances.get(&key).cloned().ok_or_else(|| {
            TokenError::InsufficientAllowance {
                spender: spender.to_string(),
                from: from.to_string(),
                requested: amount,
                allowed: 0,
            }
        })?;

        if allowance.expiration_ledger < state.current_ledger {
            return Err(TokenError::AllowanceExpired {
                expiration: allowance.expiration_ledger,
                current: state.current_ledger,
            });
        }

        if allowance.amount < amount {
            return Err(TokenError::InsufficientAllowance {
                spender: spender.to_string(),
                from: from.to_string(),
                requested: amount,
                allowed: allowance.amount,
            });
        }

        let from_bal = state.balances.get(from).copied().unwrap_or(0);
        if from_bal < amount {
            return Err(TokenError::InsufficientBalance {
                account: from.to_string(),
                requested: amount,
                available: from_bal,
            });
        }

        // Deduct balance and allowance
        *state.balances.entry(from.to_string()).or_insert(0) -= amount;
        *state.balances.entry(to.to_string()).or_insert(0) += amount;
        state.allowances.get_mut(&key).unwrap().amount -= amount;
        state.emitted_events.push(crate::events::EmittedTokenEvent {
            ledger: state.current_ledger,
            event: crate::events::TokenEventType::Transfer {
                from: from.to_string(),
                to: to.to_string(),
                amount,
            },
        });

        Ok(())
    }

    pub fn burn(
        state: &mut MockTokenState,
        from: &str,
        amount: i128,
        authorized: bool,
    ) -> Result<(), TokenError> {
        if amount < 0 {
            return Err(TokenError::NegativeAmount(amount));
        }
        if !authorized {
            return Err(TokenError::Unauthorized(from.to_string()));
        }

        let from_bal = state.balances.get(from).copied().unwrap_or(0);
        if from_bal < amount {
            return Err(TokenError::InsufficientBalance {
                account: from.to_string(),
                requested: amount,
                available: from_bal,
            });
        }

        *state.balances.entry(from.to_string()).or_insert(0) -= amount;
        state.total_supply -= amount;
        state.emitted_events.push(crate::events::EmittedTokenEvent {
            ledger: state.current_ledger,
            event: crate::events::TokenEventType::Burn {
                from: from.to_string(),
                amount,
            },
        });
        Ok(())
    }

    pub fn burn_from(
        state: &mut MockTokenState,
        spender: &str,
        from: &str,
        amount: i128,
        authorized: bool,
    ) -> Result<(), TokenError> {
        if amount < 0 {
            return Err(TokenError::NegativeAmount(amount));
        }
        if !authorized {
            return Err(TokenError::Unauthorized(spender.to_string()));
        }

        let key = (from.to_string(), spender.to_string());
        let allowance = state.allowances.get(&key).cloned().ok_or_else(|| {
            TokenError::InsufficientAllowance {
                spender: spender.to_string(),
                from: from.to_string(),
                requested: amount,
                allowed: 0,
            }
        })?;

        if allowance.expiration_ledger < state.current_ledger {
            return Err(TokenError::AllowanceExpired {
                expiration: allowance.expiration_ledger,
                current: state.current_ledger,
            });
        }

        if allowance.amount < amount {
            return Err(TokenError::InsufficientAllowance {
                spender: spender.to_string(),
                from: from.to_string(),
                requested: amount,
                allowed: allowance.amount,
            });
        }

        let from_bal = state.balances.get(from).copied().unwrap_or(0);
        if from_bal < amount {
            return Err(TokenError::InsufficientBalance {
                account: from.to_string(),
                requested: amount,
                available: from_bal,
            });
        }

        *state.balances.entry(from.to_string()).or_insert(0) -= amount;
        state.total_supply -= amount;
        state.allowances.get_mut(&key).unwrap().amount -= amount;

        Ok(())
    }

    pub fn verify_supply_invariant(state: &MockTokenState) -> Result<(), TokenError> {
        let sum = state.total_balance_sum();
        if sum != state.total_supply {
            Err(TokenError::SupplyInvariantViolation {
                expected: state.total_supply,
                actual: sum,
            })
        } else {
            Ok(())
        }
    }

    pub fn decimals(state: &MockTokenState) -> u32 {
        state.metadata.as_ref().map(|m| m.decimal).unwrap_or(7)
    }

    pub fn name(state: &MockTokenState) -> String {
        state
            .metadata
            .as_ref()
            .map(|m| m.name.clone())
            .unwrap_or_default()
    }

    pub fn symbol(state: &MockTokenState) -> String {
        state
            .metadata
            .as_ref()
            .map(|m| m.symbol.clone())
            .unwrap_or_default()
    }

    pub fn batch_transfer(
        state: &mut MockTokenState,
        transfers: &[(&str, &str, i128)],
        authorized: bool,
    ) -> Result<(), TokenError> {
        let mut snapshot = state.clone();
        for &(from, to, amount) in transfers {
            Self::transfer(&mut snapshot, from, to, amount, authorized)?;
        }
        *state = snapshot;
        Ok(())
    }

    pub fn clawback(
        state: &mut MockTokenState,
        admin: &str,
        from: &str,
        amount: i128,
        is_admin_authorized: bool,
    ) -> Result<(), TokenError> {
        if amount < 0 {
            return Err(TokenError::NegativeAmount(amount));
        }
        if !is_admin_authorized {
            return Err(TokenError::Unauthorized(admin.to_string()));
        }

        let from_bal = state.balances.get(from).copied().unwrap_or(0);
        if from_bal < amount {
            return Err(TokenError::InsufficientBalance {
                account: from.to_string(),
                requested: amount,
                available: from_bal,
            });
        }

        state.balances.insert(from.to_string(), from_bal - amount);
        state.total_supply -= amount;

        state.emitted_events.push(crate::events::EmittedTokenEvent {
            ledger: state.current_ledger,
            event: crate::events::TokenEventType::Clawback {
                admin: admin.to_string(),
                from: from.to_string(),
                amount,
            },
        });

        Ok(())
    }

    pub fn reset_allowance(
        state: &mut MockTokenState,
        from: &str,
        spender: &str,
        authorized: bool,
    ) -> Result<(), TokenError> {
        if !authorized {
            return Err(TokenError::Unauthorized(from.to_string()));
        }
        let key = (from.to_string(), spender.to_string());
        if let Some(entry) = state.allowances.get_mut(&key) {
            entry.amount = 0;
        }
        Ok(())
    }

    /// Verifies all registered allowances remain strictly non-negative.
    pub fn verify_allowance_invariants(state: &MockTokenState) -> Result<(), TokenError> {
        for ((from, spender), entry) in &state.allowances {
            if entry.amount < 0 {
                return Err(TokenError::NegativeAllowance {
                    from: from.clone(),
                    spender: spender.clone(),
                    amount: entry.amount,
                });
            }
        }
        Ok(())
    }

    /// Verifies that total_supply matches the sum of all account balances.
    pub fn verify_supply_invariants(state: &MockTokenState) -> Result<(), TokenError> {
        let actual_sum = state.total_balance_sum();
        if state.total_supply != actual_sum {
            return Err(TokenError::SupplyInvariantViolation {
                expected: state.total_supply,
                actual: actual_sum,
            });
        }
        Ok(())
    }
}
