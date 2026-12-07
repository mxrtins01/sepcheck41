use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, panic_with_error, Address, Env, IntoVal,
    Map, MuxedAddress, String, Symbol, Val,
};

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum FixtureError {
    NegativeAmount = 1,
    PastExpiration = 2,
    InsufficientBalance = 3,
    InsufficientAllowance = 4,
}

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

#[derive(Clone, Copy, PartialEq, Eq)]
enum TokenBehavior {
    /// Conformant SEP-41 v0.5.2 reference emitting single-value/vec event payloads (and map for muxed transfers).
    Reference,
    /// Conformant SEP-41 v0.5.2 reference emitting map event payloads for all events.
    ReferenceMapEvents,
    /// Isolated defect: ignores allowance `live_until_ledger` expiration.
    IgnoreAllowanceExpiry,
    /// Isolated defect: emits no SEP-41 events.
    MissingEvents,
    /// Isolated defect: emits `amount + 1` in `transfer` event data.
    WrongTransferEventAmount,
    /// Isolated defect: omits `require_auth()` checks.
    MissingAuth,
    /// Isolated defect: accepts negative amounts in `transfer`.
    AcceptNegativeTransferAmount,
    /// Isolated defect: credits recipient with `amount - 1` instead of `amount` on `transfer`.
    WrongBalanceMutation,
    /// Isolated defect: fails to decrement allowance in `transfer_from`.
    WrongAllowanceMutation,
    /// Isolated defect: accepts `approve` with `amount > 0` and `live_until_ledger < current_ledger`.
    AcceptPastApproveExpiry,
}

#[allow(deprecated)]
fn emit_transfer(
    env: &Env,
    mode: TokenBehavior,
    from: &Address,
    to: &Address,
    to_muxed_id: Option<u64>,
    amount: i128,
) {
    if mode == TokenBehavior::MissingEvents {
        return;
    }
    let event_amount = if mode == TokenBehavior::WrongTransferEventAmount {
        amount + 1
    } else {
        amount
    };
    let topics = (Symbol::new(env, "transfer"), from.clone(), to.clone());
    if mode == TokenBehavior::ReferenceMapEvents || to_muxed_id.is_some() {
        let mut map: Map<Symbol, Val> = Map::new(env);
        map.set(Symbol::new(env, "amount"), event_amount.into_val(env));
        if let Some(id) = to_muxed_id {
            map.set(Symbol::new(env, "to_muxed_id"), id.into_val(env));
        }
        env.events().publish(topics, map);
    } else {
        env.events().publish(topics, event_amount);
    }
}

#[allow(deprecated)]
fn emit_approve(
    env: &Env,
    mode: TokenBehavior,
    from: &Address,
    spender: &Address,
    amount: i128,
    live_until_ledger: u32,
) {
    if mode == TokenBehavior::MissingEvents {
        return;
    }
    let topics = (Symbol::new(env, "approve"), from.clone(), spender.clone());
    if mode == TokenBehavior::ReferenceMapEvents {
        let mut map: Map<Symbol, Val> = Map::new(env);
        map.set(Symbol::new(env, "amount"), amount.into_val(env));
        map.set(
            Symbol::new(env, "live_until_ledger"),
            live_until_ledger.into_val(env),
        );
        env.events().publish(topics, map);
    } else {
        env.events().publish(topics, (amount, live_until_ledger));
    }
}

#[allow(deprecated)]
fn emit_burn(env: &Env, mode: TokenBehavior, from: &Address, amount: i128) {
    if mode == TokenBehavior::MissingEvents {
        return;
    }
    let topics = (Symbol::new(env, "burn"), from.clone());
    if mode == TokenBehavior::ReferenceMapEvents {
        let mut map: Map<Symbol, Val> = Map::new(env);
        map.set(Symbol::new(env, "amount"), amount.into_val(env));
        env.events().publish(topics, map);
    } else {
        env.events().publish(topics, amount);
    }
}

#[allow(deprecated)]
fn emit_mint(env: &Env, mode: TokenBehavior, to: &Address, amount: i128) {
    if mode == TokenBehavior::MissingEvents {
        return;
    }
    let topics = (Symbol::new(env, "mint"), to.clone());
    if mode == TokenBehavior::ReferenceMapEvents {
        let mut map: Map<Symbol, Val> = Map::new(env);
        map.set(Symbol::new(env, "amount"), amount.into_val(env));
        env.events().publish(topics, map);
    } else {
        env.events().publish(topics, amount);
    }
}

fn core_balance(env: &Env, id: &Address) -> i128 {
    env.storage()
        .persistent()
        .get(&RefKey::Bal(id.clone()))
        .unwrap_or(0)
}

fn core_mint(env: &Env, mode: TokenBehavior, to: Address, amount: i128) {
    if amount < 0 {
        panic_with_error!(env, FixtureError::NegativeAmount);
    }
    let cur = core_balance(env, &to);
    env.storage()
        .persistent()
        .set(&RefKey::Bal(to.clone()), &(cur + amount));
    emit_mint(env, mode, &to, amount);
}

fn core_allowance(env: &Env, mode: TokenBehavior, from: Address, spender: Address) -> i128 {
    match env
        .storage()
        .persistent()
        .get::<_, RefAllowance>(&RefKey::Allow(from, spender))
    {
        Some(a) if mode == TokenBehavior::IgnoreAllowanceExpiry => a.amount,
        Some(a) if a.expiration_ledger >= env.ledger().sequence() => a.amount,
        _ => 0,
    }
}

fn core_approve(
    env: &Env,
    mode: TokenBehavior,
    from: Address,
    spender: Address,
    amount: i128,
    live_until_ledger: u32,
) {
    if mode != TokenBehavior::MissingAuth {
        from.require_auth();
    }
    if amount < 0 {
        panic_with_error!(env, FixtureError::NegativeAmount);
    }
    if mode != TokenBehavior::AcceptPastApproveExpiry
        && amount > 0
        && live_until_ledger < env.ledger().sequence()
    {
        panic_with_error!(env, FixtureError::PastExpiration);
    }
    env.storage().persistent().set(
        &RefKey::Allow(from.clone(), spender.clone()),
        &RefAllowance {
            amount,
            expiration_ledger: live_until_ledger,
        },
    );
    emit_approve(env, mode, &from, &spender, amount, live_until_ledger);
}

fn core_transfer(env: &Env, mode: TokenBehavior, from: Address, to: MuxedAddress, amount: i128) {
    if mode != TokenBehavior::MissingAuth {
        from.require_auth();
    }
    if mode != TokenBehavior::AcceptNegativeTransferAmount && amount < 0 {
        panic_with_error!(env, FixtureError::NegativeAmount);
    }
    let fb = core_balance(env, &from);
    if fb < amount {
        panic_with_error!(env, FixtureError::InsufficientBalance);
    }
    let to_addr = to.address();
    let to_muxed_id = to.id();

    env.storage()
        .persistent()
        .set(&RefKey::Bal(from.clone()), &(fb - amount));
    let tb = core_balance(env, &to_addr);
    let credit = if mode == TokenBehavior::WrongBalanceMutation && amount > 0 {
        amount - 1
    } else {
        amount
    };
    env.storage()
        .persistent()
        .set(&RefKey::Bal(to_addr.clone()), &(tb + credit));
    emit_transfer(env, mode, &from, &to_addr, to_muxed_id, amount);
}

fn core_transfer_from(
    env: &Env,
    mode: TokenBehavior,
    spender: Address,
    from: Address,
    to: Address,
    amount: i128,
) {
    if mode != TokenBehavior::MissingAuth {
        spender.require_auth();
    }
    if amount < 0 {
        panic_with_error!(env, FixtureError::NegativeAmount);
    }
    let allowed = core_allowance(env, mode, from.clone(), spender.clone());
    if allowed < amount {
        panic_with_error!(env, FixtureError::InsufficientAllowance);
    }

    if amount > 0 && mode != TokenBehavior::WrongAllowanceMutation {
        let entry: RefAllowance = env
            .storage()
            .persistent()
            .get(&RefKey::Allow(from.clone(), spender.clone()))
            .unwrap();
        env.storage().persistent().set(
            &RefKey::Allow(from.clone(), spender.clone()),
            &RefAllowance {
                amount: allowed - amount,
                expiration_ledger: entry.expiration_ledger,
            },
        );
    }

    let fb = core_balance(env, &from);
    if fb < amount {
        panic_with_error!(env, FixtureError::InsufficientBalance);
    }
    env.storage()
        .persistent()
        .set(&RefKey::Bal(from.clone()), &(fb - amount));
    let tb = core_balance(env, &to);
    env.storage()
        .persistent()
        .set(&RefKey::Bal(to.clone()), &(tb + amount));
    emit_transfer(env, mode, &from, &to, None, amount);
}

fn core_burn(env: &Env, mode: TokenBehavior, from: Address, amount: i128) {
    if mode != TokenBehavior::MissingAuth {
        from.require_auth();
    }
    if amount < 0 {
        panic_with_error!(env, FixtureError::NegativeAmount);
    }
    let fb = core_balance(env, &from);
    if fb < amount {
        panic_with_error!(env, FixtureError::InsufficientBalance);
    }
    env.storage()
        .persistent()
        .set(&RefKey::Bal(from.clone()), &(fb - amount));
    emit_burn(env, mode, &from, amount);
}

fn core_burn_from(env: &Env, mode: TokenBehavior, spender: Address, from: Address, amount: i128) {
    if mode != TokenBehavior::MissingAuth {
        spender.require_auth();
    }
    if amount < 0 {
        panic_with_error!(env, FixtureError::NegativeAmount);
    }
    let allowed = core_allowance(env, mode, from.clone(), spender.clone());
    if allowed < amount {
        panic_with_error!(env, FixtureError::InsufficientAllowance);
    }

    if amount > 0 {
        let entry: RefAllowance = env
            .storage()
            .persistent()
            .get(&RefKey::Allow(from.clone(), spender.clone()))
            .unwrap();
        env.storage().persistent().set(
            &RefKey::Allow(from.clone(), spender.clone()),
            &RefAllowance {
                amount: allowed - amount,
                expiration_ledger: entry.expiration_ledger,
            },
        );
    }

    let fb = core_balance(env, &from);
    if fb < amount {
        panic_with_error!(env, FixtureError::InsufficientBalance);
    }
    env.storage()
        .persistent()
        .set(&RefKey::Bal(from.clone()), &(fb - amount));
    emit_burn(env, mode, &from, amount);
}

macro_rules! define_fixture_token {
    ($doc:literal, $struct_name:ident, $behavior:expr, $name:literal, $symbol:literal) => {
        #[doc = $doc]
        #[contract]
        pub struct $struct_name;

        #[contractimpl]
        impl $struct_name {
            pub fn mint(env: Env, to: Address, amount: i128) {
                core_mint(&env, $behavior, to, amount);
            }

            pub fn balance(env: Env, id: Address) -> i128 {
                core_balance(&env, &id)
            }

            pub fn allowance(env: Env, from: Address, spender: Address) -> i128 {
                core_allowance(&env, $behavior, from, spender)
            }

            pub fn approve(
                env: Env,
                from: Address,
                spender: Address,
                amount: i128,
                live_until_ledger: u32,
            ) {
                core_approve(&env, $behavior, from, spender, amount, live_until_ledger);
            }

            pub fn transfer(env: Env, from: Address, to: MuxedAddress, amount: i128) {
                core_transfer(&env, $behavior, from, to, amount);
            }

            pub fn transfer_from(
                env: Env,
                spender: Address,
                from: Address,
                to: Address,
                amount: i128,
            ) {
                core_transfer_from(&env, $behavior, spender, from, to, amount);
            }

            pub fn burn(env: Env, from: Address, amount: i128) {
                core_burn(&env, $behavior, from, amount);
            }

            pub fn burn_from(env: Env, spender: Address, from: Address, amount: i128) {
                core_burn_from(&env, $behavior, spender, from, amount);
            }

            pub fn decimals(_env: Env) -> u32 {
                7
            }

            pub fn name(env: Env) -> String {
                String::from_str(&env, $name)
            }

            pub fn symbol(env: Env) -> String {
                String::from_str(&env, $symbol)
            }
        }
    };
}

define_fixture_token!(
    "Conformant SEP-41 v0.5.2 reference token (single-value/vec event payloads, map for muxed transfers).",
    ReferenceSep41Token,
    TokenBehavior::Reference,
    "Reference SEP-41",
    "REF"
);

define_fixture_token!(
    "Conformant SEP-41 v0.5.2 reference token emitting map-format event payloads for all events.",
    MapEventsReferenceToken,
    TokenBehavior::ReferenceMapEvents,
    "Reference Map SEP-41",
    "REFM"
);

define_fixture_token!(
    "Isolated defect: ignores allowance `live_until_ledger` expiration.",
    DefectiveSep41Token,
    TokenBehavior::IgnoreAllowanceExpiry,
    "Defective Expiry SEP-41",
    "BUGEXP"
);

define_fixture_token!(
    "Isolated defect: omits all SEP-41 event emissions.",
    MissingEventsToken,
    TokenBehavior::MissingEvents,
    "Missing Events SEP-41",
    "BUGEVT"
);

define_fixture_token!(
    "Isolated defect: emits `amount + 1` in transfer event payloads.",
    WrongEventPayloadToken,
    TokenBehavior::WrongTransferEventAmount,
    "Wrong Event Payload SEP-41",
    "BUGPAY"
);

define_fixture_token!(
    "Isolated defect: omits `require_auth()` authorization checks.",
    MissingAuthToken,
    TokenBehavior::MissingAuth,
    "Missing Auth SEP-41",
    "BUGAUTH"
);

define_fixture_token!(
    "Isolated defect: accepts negative transfer amounts.",
    NegativeAmountToken,
    TokenBehavior::AcceptNegativeTransferAmount,
    "Negative Amount SEP-41",
    "BUGNEG"
);

define_fixture_token!(
    "Isolated defect: credits recipient `amount - 1` instead of `amount` on transfer.",
    WrongBalanceMutationToken,
    TokenBehavior::WrongBalanceMutation,
    "Wrong Balance SEP-41",
    "BUGBAL"
);

define_fixture_token!(
    "Isolated defect: fails to decrement allowance during `transfer_from`.",
    WrongAllowanceMutationToken,
    TokenBehavior::WrongAllowanceMutation,
    "Wrong Allowance SEP-41",
    "BUGALW"
);

define_fixture_token!(
    "Isolated defect: accepts `approve` with `amount > 0` and `live_until_ledger < current_ledger`.",
    AcceptsPastApproveToken,
    TokenBehavior::AcceptPastApproveExpiry,
    "Past Approve SEP-41",
    "BUGPST"
);
