use soroban_sdk::{Env, IntoVal, Topics, Val};

/// Publishes a contract event with the given topics and data.
///
/// This is a thin wrapper around `env.events().publish(...)` so every
/// contract emits events through one place. The wire encoding is exactly
/// what `publish` produces (topics tuple + data value), so indexers that
/// consume these events are unaffected by this wrapper.
///
/// `Events::publish` is deprecated in soroban-sdk 26 in favour of typed
/// `#[contractevent]` structs. Migrating changes the on-chain event
/// encoding, which downstream indexers depend on, so it is tracked as a
/// deliberate follow-up (Astraguard/Contracts#8) instead of a drive-by
/// change. Until then, this is the single place the deprecation is allowed.
#[allow(deprecated)] // Intentional until #8 migrates to #[contractevent]; see doc comment.
pub fn publish<T, D>(env: &Env, topics: T, data: D)
where
    T: Topics,
    D: IntoVal<Env, Val>,
{
    env.events().publish(topics, data);
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::{Address as _, Events as _};
    use soroban_sdk::{contract, contractimpl, vec, Address, Symbol};

    #[contract]
    struct EventsTestContract;

    #[contractimpl]
    impl EventsTestContract {
        pub fn emit(env: Env, who: Address, amount: i128) {
            publish(&env, (Symbol::new(&env, "created"), 7u64), (who, amount));
        }

        pub fn emit_single_topic(env: Env, who: Address) {
            publish(&env, (Symbol::new(&env, "committee_added"),), who);
        }
    }

    /// The wrapper must produce exactly the encoding `env.events().publish`
    /// produces: the topics tuple as the topic list and `data` as the body,
    /// attributed to the calling contract.
    #[test]
    fn publish_emits_topics_and_data_from_calling_contract() {
        let env = Env::default();
        let id = env.register(EventsTestContract, ());
        let client = EventsTestContractClient::new(&env, &id);
        let who = Address::generate(&env);

        client.emit(&who, &500i128);

        assert_eq!(
            env.events().all(),
            vec![
                &env,
                (
                    id.clone(),
                    (Symbol::new(&env, "created"), 7u64).into_val(&env),
                    (who.clone(), 500i128).into_val(&env),
                ),
            ]
        );
    }

    #[test]
    fn publish_supports_single_topic_tuples() {
        let env = Env::default();
        let id = env.register(EventsTestContract, ());
        let client = EventsTestContractClient::new(&env, &id);
        let who = Address::generate(&env);

        client.emit_single_topic(&who);

        assert_eq!(
            env.events().all(),
            vec![
                &env,
                (
                    id.clone(),
                    (Symbol::new(&env, "committee_added"),).into_val(&env),
                    who.into_val(&env),
                ),
            ]
        );
    }
}
