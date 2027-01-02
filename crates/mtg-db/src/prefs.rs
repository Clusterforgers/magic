//! Account preferences: one row per account with the default stops, the end-turn-by-hand choice, the auto choices
//! (smart stops among them), the hand sort and whether Full Control stays held.
//! Every query names the account, so one account never reads or changes another's row.

use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::error::DbError;

/// The stored preferences of one account.
// One flag per column: the settings are independent of each other.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq)]
pub struct StoredPrefs {
    /// A JSON array of stops, as the server wrote it.
    pub default_stops: Value,
    /// Whether the account's seats end their own turns by hand.
    pub end_turn_by_hand: bool,
    /// Whether the account's seats have the server order their triggers by timestamp.
    pub auto_order_triggers: bool,
    /// Whether the account's seats have the server assign their combat damage.
    pub auto_assign_damage: bool,
    /// Whether the account's seats have smart stops.
    pub auto_smart_stops: bool,
    /// Whether the account's seats are passed for at every triggered ability on top of the stack.
    pub auto_skip_triggers: bool,
    /// Whether the account's seats pay every mana cost the automatic payment can make at once.
    pub auto_pay: bool,
    /// Whether those seats also pay at once with life, sacrifices and other costs, never with their last life.
    pub auto_pay_all: bool,
    /// Whether a payment that can be made in one way only is asked too.
    pub show_payment: bool,
    /// A JSON array of the abilities the account's seats always yield to, as the server wrote it.
    pub auto_yields: Value,
    /// The JSON of the hand sort, as the server wrote it; `None` while the account kept the default.
    pub hand_sort: Option<Value>,
    /// Whether the account's seats start every game in Full Control held.
    pub full_control_held: bool,
    /// Which objects on top of the stack the seats of the account are asked at, as the server wrote it (`All` by default).
    pub stack_stops: String,
    /// Whether the account's seats skip the stops with nothing new to do.
    pub skip_idle: bool,
    /// Whether a payment is made for the account's seats where nothing they hold needs the mana.
    pub pay_settled: bool,
}

/// The stops an account that saved none has pinned: its own declare attackers step and its postcombat main phase.
#[must_use]
pub fn default_stops() -> Value {
    json!([
        {"side": "Own", "step": "DeclareAttackers", "keep": true},
        {"side": "Own", "step": "Main2", "keep": true},
    ])
}

impl Default for StoredPrefs {
    fn default() -> Self {
        Self {
            default_stops: default_stops(),
            end_turn_by_hand: false,
            auto_order_triggers: false,
            auto_assign_damage: false,
            auto_smart_stops: false,
            auto_skip_triggers: false,
            auto_pay: false,
            auto_pay_all: false,
            show_payment: false,
            auto_yields: Value::Array(Vec::new()),
            hand_sort: None,
            full_control_held: false,
            stack_stops: "All".to_owned(),
            skip_idle: false,
            pay_settled: false,
        }
    }
}

/// Reads and writes account preferences.
#[derive(Debug, Clone)]
pub struct PrefsRepo {
    pool: PgPool,
}

impl PrefsRepo {
    pub(crate) fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// The preferences of `user`; the defaults when none were saved.
    pub async fn get(&self, user: Uuid) -> Result<StoredPrefs, DbError> {
        let row = sqlx::query!(
            "SELECT default_stops, end_turn_by_hand, auto_order_triggers, auto_assign_damage, auto_smart_stops, auto_skip_triggers, auto_pay, auto_pay_all, show_payment, auto_yields, hand_sort, full_control_held, stack_stops, skip_idle, pay_settled FROM user_prefs WHERE user_id = $1",
            user
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map_or_else(StoredPrefs::default, |row| StoredPrefs {
            default_stops: row.default_stops,
            end_turn_by_hand: row.end_turn_by_hand,
            auto_order_triggers: row.auto_order_triggers,
            auto_assign_damage: row.auto_assign_damage,
            auto_smart_stops: row.auto_smart_stops,
            auto_skip_triggers: row.auto_skip_triggers,
            auto_pay: row.auto_pay,
            auto_pay_all: row.auto_pay_all,
            show_payment: row.show_payment,
            auto_yields: row.auto_yields,
            hand_sort: row.hand_sort,
            full_control_held: row.full_control_held,
            stack_stops: row.stack_stops,
            skip_idle: row.skip_idle,
            pay_settled: row.pay_settled,
        }))
    }

    /// Replaces the preferences of `user`.
    pub async fn put(&self, user: Uuid, prefs: &StoredPrefs) -> Result<(), DbError> {
        sqlx::query!(
            "INSERT INTO user_prefs (user_id, default_stops, end_turn_by_hand, auto_order_triggers, auto_assign_damage, auto_smart_stops, auto_skip_triggers, auto_pay, auto_pay_all, show_payment, auto_yields, hand_sort, full_control_held, stack_stops, skip_idle, pay_settled)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)
             ON CONFLICT (user_id) DO UPDATE
             SET default_stops = EXCLUDED.default_stops,
                 end_turn_by_hand = EXCLUDED.end_turn_by_hand,
                 auto_order_triggers = EXCLUDED.auto_order_triggers,
                 auto_assign_damage = EXCLUDED.auto_assign_damage,
                 auto_smart_stops = EXCLUDED.auto_smart_stops,
                 auto_skip_triggers = EXCLUDED.auto_skip_triggers,
                 auto_pay = EXCLUDED.auto_pay,
                 auto_pay_all = EXCLUDED.auto_pay_all,
                 show_payment = EXCLUDED.show_payment,
                 auto_yields = EXCLUDED.auto_yields,
                 hand_sort = EXCLUDED.hand_sort,
                 full_control_held = EXCLUDED.full_control_held,
                 stack_stops = EXCLUDED.stack_stops,
                 skip_idle = EXCLUDED.skip_idle,
                 pay_settled = EXCLUDED.pay_settled,
                 updated_at = now()",
            user,
            prefs.default_stops,
            prefs.end_turn_by_hand,
            prefs.auto_order_triggers,
            prefs.auto_assign_damage,
            prefs.auto_smart_stops,
            prefs.auto_skip_triggers,
            prefs.auto_pay,
            prefs.auto_pay_all,
            prefs.show_payment,
            prefs.auto_yields,
            prefs.hand_sort,
            prefs.full_control_held,
            prefs.stack_stops,
            prefs.skip_idle,
            prefs.pay_settled
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Deletes the row of `user` inside the caller's transaction `tx`; 0 or 1, and 0 on a database not migrated yet.
    pub async fn delete_all_of(tx: &mut PgConnection, user: Uuid) -> Result<u64, DbError> {
        let migrated =
            sqlx::query_scalar!(r#"SELECT to_regclass('user_prefs') IS NOT NULL AS "migrated!""#)
                .fetch_one(&mut *tx)
                .await?;
        if !migrated {
            return Ok(0);
        }
        let deleted = sqlx::query!("DELETE FROM user_prefs WHERE user_id = $1", user)
            .execute(&mut *tx)
            .await?;
        Ok(deleted.rows_affected())
    }
}
