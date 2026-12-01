use soroban_sdk::{contract, contractimpl, contracttype, Address, Env, String};

#[contracttype]
#[derive(Clone)]
pub enum RefKey {
    Bal(Address),
    Allow(Address, Address),
}

#[contracttype]
#[derive(Clone)]
pub struct RefAllowance {
    pub amount: i128,
    pub expiration_ledger: u32,
}

/// Minimal conforming SEP-41 reference token contract for host conformance testing.
#[contract]
pub struct ReferenceSep41Token;

#[contractimpl]
impl ReferenceSep41Token {
    pub fn mint(env: Env, to: Address, amount: i128) {
        let cur = Self::balance(env.clone(), to.clone());
        env.storage().persistent().set(&RefKey::Bal(to), &(cur + amount));
    }

    pub fn balance(env: Env, id: Address) -> i128 {
        env.storage().persistent().get(&RefKey::Bal(id)).unwrap_or(0)
    }

    pub fn allowance(env: Env, from: Address, spender: Address) -> i128 {
        match env.storage().persistent().get::<_, RefAllowance>(&RefKey::Allow(from, spender)) {
            Some(a) if a.expiration_ledger >= env.ledger().sequence() => a.amount,
            _ => 0,
        }
    }

    pub fn approve(env: Env, from: Address, spender: Address, amount: i128, expiration_ledger: u32) {
        from.require_auth();
        env.storage().persistent().set(
            &RefKey::Allow(from, spender),
            &RefAllowance {
                amount,
                expiration_ledger,
            },
        );
    }

    pub fn transfer(env: Env, from: Address, to: Address, amount: i128) {
        from.require_auth();
        assert!(amount >= 0, "negative amount");
        let fb = Self::balance(env.clone(), from.clone());
        assert!(fb >= amount, "insufficient balance");
        env.storage().persistent().set(&RefKey::Bal(from), &(fb - amount));
        let tb = Self::balance(env.clone(), to.clone());
        env.storage().persistent().set(&RefKey::Bal(to), &(tb + amount));
    }

    pub fn transfer_from(env: Env, spender: Address, from: Address, to: Address, amount: i128) {
        spender.require_auth();
        let allowed = Self::allowance(env.clone(), from.clone(), spender.clone());
        assert!(allowed >= amount, "insufficient allowance");
        let entry: RefAllowance = env
            .storage()
            .persistent()
            .get(&RefKey::Allow(from.clone(), spender.clone()))
            .unwrap();
        env.storage().persistent().set(
            &RefKey::Allow(from.clone(), spender),
            &RefAllowance {
                amount: allowed - amount,
                expiration_ledger: entry.expiration_ledger,
            },
        );
        let fb = Self::balance(env.clone(), from.clone());
        assert!(fb >= amount, "insufficient balance");
        env.storage().persistent().set(&RefKey::Bal(from), &(fb - amount));
        let tb = Self::balance(env.clone(), to.clone());
        env.storage().persistent().set(&RefKey::Bal(to), &(tb + amount));
    }

    pub fn burn(env: Env, from: Address, amount: i128) {
        from.require_auth();
        assert!(amount >= 0, "negative amount");
        let fb = Self::balance(env.clone(), from.clone());
        assert!(fb >= amount, "insufficient balance");
        env.storage().persistent().set(&RefKey::Bal(from), &(fb - amount));
    }

    pub fn burn_from(env: Env, spender: Address, from: Address, amount: i128) {
        spender.require_auth();
        assert!(amount >= 0, "negative amount");
        let allowed = Self::allowance(env.clone(), from.clone(), spender.clone());
        assert!(allowed >= amount, "insufficient allowance");
        let entry: RefAllowance = env
            .storage()
            .persistent()
            .get(&RefKey::Allow(from.clone(), spender.clone()))
            .unwrap();
        env.storage().persistent().set(
            &RefKey::Allow(from.clone(), spender),
            &RefAllowance {
                amount: allowed - amount,
                expiration_ledger: entry.expiration_ledger,
            },
        );
        let fb = Self::balance(env.clone(), from.clone());
        assert!(fb >= amount, "insufficient balance");
        env.storage().persistent().set(&RefKey::Bal(from), &(fb - amount));
    }

    pub fn decimals(_env: Env) -> u32 {
        7
    }

    pub fn name(env: Env) -> String {
        String::from_str(&env, "Reference SEP-41")
    }

    pub fn symbol(env: Env) -> String {
        String::from_str(&env, "REF")
    }
}

/// Intentionally defective SEP-41 token that ignores allowance expiration_ledger,
/// proving the host conformance runner detects real behavioral non-conformance.
#[contract]
pub struct DefectiveSep41Token;

#[contractimpl]
impl DefectiveSep41Token {
    pub fn mint(env: Env, to: Address, amount: i128) {
        let cur = Self::balance(env.clone(), to.clone());
        env.storage().persistent().set(&RefKey::Bal(to), &(cur + amount));
    }

    pub fn balance(env: Env, id: Address) -> i128 {
        env.storage().persistent().get(&RefKey::Bal(id)).unwrap_or(0)
    }

    // BUG: Ignores expiration_ledger!
    pub fn allowance(env: Env, from: Address, spender: Address) -> i128 {
        env.storage()
            .persistent()
            .get::<_, RefAllowance>(&RefKey::Allow(from, spender))
            .map(|a| a.amount)
            .unwrap_or(0)
    }

    pub fn approve(env: Env, from: Address, spender: Address, amount: i128, expiration_ledger: u32) {
        from.require_auth();
        env.storage().persistent().set(
            &RefKey::Allow(from, spender),
            &RefAllowance {
                amount,
                expiration_ledger,
            },
        );
    }

    pub fn transfer(env: Env, from: Address, to: Address, amount: i128) {
        from.require_auth();
        let fb = Self::balance(env.clone(), from.clone());
        env.storage().persistent().set(&RefKey::Bal(from), &(fb - amount));
        let tb = Self::balance(env.clone(), to.clone());
        env.storage().persistent().set(&RefKey::Bal(to), &(tb + amount));
    }

    pub fn transfer_from(env: Env, spender: Address, from: Address, to: Address, amount: i128) {
        spender.require_auth();
        let entry: RefAllowance = env
            .storage()
            .persistent()
            .get(&RefKey::Allow(from.clone(), spender.clone()))
            .unwrap();
        env.storage().persistent().set(
            &RefKey::Allow(from.clone(), spender),
            &RefAllowance {
                amount: entry.amount - amount,
                expiration_ledger: entry.expiration_ledger,
            },
        );
        let fb = Self::balance(env.clone(), from.clone());
        env.storage().persistent().set(&RefKey::Bal(from), &(fb - amount));
        let tb = Self::balance(env.clone(), to.clone());
        env.storage().persistent().set(&RefKey::Bal(to), &(tb + amount));
    }

    pub fn burn(env: Env, from: Address, amount: i128) {
        from.require_auth();
        let fb = Self::balance(env.clone(), from.clone());
        env.storage().persistent().set(&RefKey::Bal(from), &(fb - amount));
    }

    pub fn decimals(_env: Env) -> u32 {
        7
    }

    pub fn name(env: Env) -> String {
        String::from_str(&env, "Defective SEP-41")
    }

    pub fn symbol(env: Env) -> String {
        String::from_str(&env, "BUG")
    }
}
