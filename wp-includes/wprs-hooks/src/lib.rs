#![forbid(unsafe_code)]
//! Request-owned implementation of wp-includes/plugin.php and class-wp-hook.php.
//! Callback tables can be frozen at boot. Counts, active iterations, stack and
//! registrations made by callbacks are always local to one request.

mod state_map;

pub use state_map::StateMap;

use indexmap::IndexMap;
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};
use wprs_php::Value;

pub type CallbackFn<C> = Arc<dyn Fn(&mut C, &[Value]) -> Value + Send + Sync>;
type Table<C> = BTreeMap<i64, IndexMap<String, Callback<C>>>;

pub struct Callback<C> {
    pub function: CallbackFn<C>,
    pub accepted_args: i64,
}
impl<C> Clone for Callback<C> {
    fn clone(&self) -> Self {
        Self {
            function: Arc::clone(&self.function),
            accepted_args: self.accepted_args,
        }
    }
}

/// A frozen registry has no request state and can be shared by all workers.
pub struct Registry<C> {
    tables: HashMap<String, Arc<Table<C>>>,
}
impl<C> Default for Registry<C> {
    fn default() -> Self {
        Self {
            tables: HashMap::new(),
        }
    }
}
impl<C> Clone for Registry<C> {
    fn clone(&self) -> Self {
        Self {
            tables: self.tables.clone(),
        }
    }
}
impl<C> Registry<C> {
    /// wp-includes/plugin.php::add_filter / WP_Hook::add_filter at boot.
    /// Callback IDs are explicit stable Rust tokens; duplicate IDs replace in place.
    pub fn add(&mut self, name: &str, id: &str, priority: i64, callback: Callback<C>) {
        Arc::make_mut(self.tables.entry(name.into()).or_default())
            .entry(priority)
            .or_default()
            .insert(id.into(), callback);
    }
}

struct Iteration {
    priorities: Vec<i64>,
    index: usize,
    current_priority: Option<i64>,
}
struct Hook<C> {
    callbacks: Arc<Table<C>>,
    iterations: Vec<Iteration>,
    doing_action: bool,
}
impl<C> Hook<C> {
    fn new(callbacks: Arc<Table<C>>) -> Self {
        Self {
            callbacks,
            iterations: Vec::new(),
            doing_action: false,
        }
    }

    /// Port of class-wp-hook.php::resort_active_iterations, including the pointer
    /// adjustment when a removed current priority is reintroduced mid-dispatch.
    fn resort(&mut self, new_priority: Option<i64>, priority_existed: bool) {
        let priorities: Vec<i64> = self.callbacks.keys().copied().collect();
        for iteration in &mut self.iterations {
            if priorities.is_empty() {
                iteration.priorities.clear();
                iteration.index = 0;
                continue;
            }
            let Some(current) = iteration.priorities.get(iteration.index).copied() else {
                continue;
            };
            let mut next = priorities.clone();
            if current < next[0] {
                next.insert(0, current);
                iteration.priorities = next;
                iteration.index = 0;
                continue;
            }
            let mut index = next
                .iter()
                .position(|priority| *priority >= current)
                .unwrap_or(next.len());
            if new_priority.is_some()
                && new_priority == iteration.current_priority
                && !priority_existed
            {
                let previous = if index == next.len() {
                    next.len().checked_sub(1)
                } else {
                    index.checked_sub(1)
                };
                match previous {
                    None => index = 0,
                    Some(previous) if Some(next[previous]) == new_priority => index = previous,
                    _ => {}
                }
            }
            iteration.priorities = next;
            iteration.index = index;
        }
    }
}

/// Implement on a request's owned Ctx. Callbacks can freely reenter hooks or
/// register/remove callbacks because no registry borrow is held across a call.
pub trait HookContext: Sized {
    fn hooks(&mut self) -> &mut Hooks<Self>;
}

pub struct Hooks<C> {
    base: Arc<Registry<C>>,
    // None is a tombstone masking a boot registration. Detached active Hook
    // instances survive removal, just as a running PHP WP_Hook object does.
    overlay: HashMap<String, Option<usize>>,
    instances: Vec<Hook<C>>,
    stack: Vec<String>,
    action_counts: HashMap<String, u64>,
    filter_counts: HashMap<String, u64>,
    aborted: bool,
}
impl<C> Default for Hooks<C> {
    fn default() -> Self {
        Self::new(Arc::new(Registry::default()))
    }
}
impl<C> Hooks<C> {
    pub fn new(base: Arc<Registry<C>>) -> Self {
        Self {
            base,
            overlay: HashMap::new(),
            instances: Vec::new(),
            stack: Vec::new(),
            action_counts: HashMap::new(),
            filter_counts: HashMap::new(),
            aborted: false,
        }
    }
    /// Stop callbacks while a request-owned subsystem carries a typed failure.
    /// Active dispatch frames still unwind normally; the subsystem boundary
    /// resumes dispatch after taking its error.
    pub fn abort(&mut self) {
        self.aborted = true;
    }
    pub fn is_aborted(&self) -> bool {
        self.aborted
    }
    pub fn resume(&mut self) {
        self.aborted = false;
    }
    /// Whether a named filter or the global `all` hook can observe a filter call.
    pub fn observes_filter(&self, name: &str) -> bool {
        !self.aborted && (self.exists("all") || self.exists(name))
    }
    /// Preserve `did_filter` when an unobserved value need not be materialized.
    pub fn record_unobserved_filter(&mut self, name: &str) {
        debug_assert!(!self.observes_filter(name));
        if !self.aborted {
            self.count_filter(name);
        }
    }
    fn count_filter(&mut self, name: &str) {
        if let Some(count) = self.filter_counts.get_mut(name) {
            *count += 1;
        } else {
            self.filter_counts.insert(name.into(), 1);
        }
    }
    fn exists(&self, name: &str) -> bool {
        match self.overlay.get(name) {
            Some(id) => id.is_some(),
            None => self.base.tables.contains_key(name),
        }
    }
    fn lookup(&mut self, name: &str) -> Option<usize> {
        if let Some(id) = self.overlay.get(name) {
            return *id;
        }
        let callbacks = self.base.tables.get(name)?.clone();
        let id = self.instances.len();
        self.instances.push(Hook::new(callbacks));
        self.overlay.insert(name.into(), Some(id));
        Some(id)
    }
    fn ensure(&mut self, name: &str) -> usize {
        if let Some(id) = self.lookup(name) {
            return id;
        }
        let id = self.instances.len();
        self.instances.push(Hook::new(Arc::new(Table::new())));
        self.overlay.insert(name.into(), Some(id));
        id
    }

    /// wp-includes/plugin.php::add_filter / add_action; the callback ID identifies
    /// the same Rust callable across add/remove/has operations.
    pub fn add(
        &mut self,
        name: &str,
        callback_id: &str,
        priority: i64,
        callback: Callback<C>,
    ) -> bool {
        let id = self.ensure(name);
        let hook = &mut self.instances[id];
        let existed = hook.callbacks.contains_key(&priority);
        Arc::make_mut(&mut hook.callbacks)
            .entry(priority)
            .or_default()
            .insert(callback_id.into(), callback);
        hook.resort(Some(priority), existed);
        true
    }

    /// wp-includes/plugin.php::remove_filter / remove_action and WP_Hook::remove_filter.
    pub fn remove(&mut self, name: &str, callback_id: &str, priority: i64) -> bool {
        let Some(id) = self.lookup(name) else {
            return false;
        };
        let hook = &mut self.instances[id];
        let Some(callbacks) = Arc::make_mut(&mut hook.callbacks).get_mut(&priority) else {
            return false;
        };
        let existed = callbacks.shift_remove(callback_id).is_some();
        if existed && callbacks.is_empty() {
            Arc::make_mut(&mut hook.callbacks).remove(&priority);
            hook.resort(None, false);
        }
        if hook.callbacks.is_empty() {
            self.overlay.insert(name.into(), None);
        }
        existed
    }

    /// wp-includes/plugin.php::remove_all_filters / remove_all_actions.
    pub fn remove_all(&mut self, name: &str, priority: Option<i64>) -> bool {
        if let Some(id) = self.lookup(name) {
            let hook = &mut self.instances[id];
            if let Some(priority) = priority {
                Arc::make_mut(&mut hook.callbacks).remove(&priority);
            } else {
                Arc::make_mut(&mut hook.callbacks).clear();
            }
            hook.resort(None, false);
            if hook.callbacks.is_empty() {
                self.overlay.insert(name.into(), None);
            }
        }
        true
    }

    /// wp-includes/plugin.php::has_filter / has_action and WP_Hook::has_filter.
    /// A callback-only lookup returns its first priority (including zero).
    pub fn has(&mut self, name: &str, callback: Option<&str>, priority: Option<i64>) -> Value {
        let Some(id) = self.lookup(name) else {
            return Value::Bool(false);
        };
        let table = &self.instances[id].callbacks;
        let Some(callback) = callback else {
            return Value::Bool(table.values().any(|group| !group.is_empty()));
        };
        if let Some(priority) = priority {
            return Value::Bool(
                table
                    .get(&priority)
                    .is_some_and(|group| group.contains_key(callback)),
            );
        }
        table
            .iter()
            .find(|(_, group)| group.contains_key(callback))
            .map_or(Value::Bool(false), |(priority, _)| Value::Int(*priority))
    }

    /// The number of callbacks attached to a hook, over all priorities.
    pub fn callback_count(&mut self, name: &str) -> usize {
        let Some(id) = self.lookup(name) else {
            return 0;
        };
        self.instances[id]
            .callbacks
            .values()
            .map(|group| group.len())
            .sum()
    }

    /// wp-includes/plugin.php::current_filter / current_action.
    pub fn current(&self) -> Option<&str> {
        self.stack.last().map(String::as_str)
    }
    /// wp-includes/plugin.php::doing_filter / doing_action (these are aliases).
    pub fn doing(&self, name: Option<&str>) -> bool {
        name.map_or(!self.stack.is_empty(), |name| {
            self.stack.iter().any(|current| current == name)
        })
    }
    /// wp-includes/plugin.php::did_action.
    pub fn did_action(&self, name: &str) -> u64 {
        self.action_counts.get(name).copied().unwrap_or(0)
    }
    /// wp-includes/plugin.php::did_filter.
    pub fn did_filter(&self, name: &str) -> u64 {
        self.filter_counts.get(name).copied().unwrap_or(0)
    }
    /// class-wp-hook.php::current_priority exposes the first active iteration.
    pub fn current_priority(&mut self, name: &str) -> Option<i64> {
        let id = self.lookup(name)?;
        let iteration = self.instances[id].iterations.first()?;
        iteration.priorities.get(iteration.index).copied()
    }
}

/// Port of wp-includes/plugin.php::apply_filters (value API).
pub fn apply_filters<C: HookContext>(
    ctx: &mut C,
    name: &str,
    value: Value,
    extra: &[Value],
) -> Value {
    if ctx.hooks().is_aborted() {
        return value;
    }
    ctx.hooks().count_filter(name);
    let all = if let Some(id) = ctx.hooks().lookup("all") {
        ctx.hooks().stack.push(name.into());
        let mut all_args = Vec::with_capacity(extra.len() + 2);
        all_args.push(Value::String(name.as_bytes().to_vec()));
        all_args.push(value.clone());
        all_args.extend_from_slice(extra);
        dispatch(ctx, id, Value::Null, all_args, Dispatch::All);
        ctx.hooks().exists("all")
    } else {
        false
    };
    let Some(id) = ctx.hooks().lookup(name) else {
        if all {
            ctx.hooks().stack.pop();
        }
        return value;
    };
    if !all {
        ctx.hooks().stack.push(name.into());
    }
    let mut args = Vec::with_capacity(extra.len() + 1);
    args.push(value.clone());
    args.extend_from_slice(extra);
    let result = dispatch(ctx, id, value, args, Dispatch::Filter);
    ctx.hooks().stack.pop();
    result
}

/// Port of wp-includes/plugin.php::do_action, including its PHP4-style
/// single-element array wrapping of the first object argument.
pub fn do_action<C: HookContext>(ctx: &mut C, name: &str, args: &[Value]) {
    if ctx.hooks().is_aborted() {
        return;
    }
    *ctx.hooks().action_counts.entry(name.into()).or_default() += 1;
    if ctx.hooks().exists("all") {
        ctx.hooks().stack.push(name.into());
        let mut all_args = vec![Value::String(name.as_bytes().to_vec())];
        all_args.extend_from_slice(args);
        if let Some(id) = ctx.hooks().lookup("all") {
            dispatch(ctx, id, Value::Null, all_args, Dispatch::All);
        }
    }
    let Some(id) = ctx.hooks().lookup(name) else {
        if ctx.hooks().exists("all") {
            ctx.hooks().stack.pop();
        }
        return;
    };
    if !ctx.hooks().exists("all") {
        ctx.hooks().stack.push(name.into());
    }
    let mut args = if args.is_empty() {
        vec![Value::String(Vec::new())]
    } else {
        args.to_vec()
    };
    let wrapped = if let Some(Value::Array(array)) = args.first() {
        let mut entries = array.iter();
        match (entries.next(), entries.next()) {
            (Some((wprs_php::Key::Int(0), object @ Value::Object { .. })), None) => {
                Some(object.clone())
            }
            _ => None,
        }
    } else {
        None
    };
    if let Some(object) = wrapped {
        args[0] = object;
    }
    dispatch(ctx, id, Value::String(Vec::new()), args, Dispatch::Action);
    ctx.hooks().stack.pop();
}

#[derive(Clone, Copy, PartialEq)]
enum Dispatch {
    Filter,
    Action,
    All,
}

/// Port of wp-includes/class-wp-hook.php::WP_Hook::apply_filters,
/// WP_Hook::do_action and WP_Hook::do_all_hook. Take a priority's
/// callback snapshot before calling user code, mirroring PHP foreach/COW rules.
fn dispatch<C: HookContext>(
    ctx: &mut C,
    id: usize,
    mut value: Value,
    mut args: Vec<Value>,
    kind: Dispatch,
) -> Value {
    let hooks = ctx.hooks();
    let hook = &mut hooks.instances[id];
    if kind == Dispatch::Action {
        hook.doing_action = true;
    }
    if hook.callbacks.is_empty() || hooks.aborted {
        if kind == Dispatch::Action && hook.iterations.is_empty() {
            hook.doing_action = false;
        }
        return value;
    }
    let level = hook.iterations.len();
    hook.iterations.push(Iteration {
        priorities: hook.callbacks.keys().copied().collect(),
        index: 0,
        current_priority: None,
    });
    loop {
        if ctx.hooks().is_aborted() {
            break;
        }
        let hooks = ctx.hooks();
        let hook = &mut hooks.instances[id];
        let frame = &mut hook.iterations[level];
        let Some(priority) = frame.priorities.get(frame.index).copied() else {
            break;
        };
        if kind != Dispatch::All {
            frame.current_priority = Some(priority);
        }
        let callbacks: Vec<Callback<C>> = hook
            .callbacks
            .get(&priority)
            .map(|group| group.values().cloned().collect())
            .unwrap_or_default();
        for callback in callbacks {
            if ctx.hooks().is_aborted() {
                break;
            }
            if kind != Dispatch::All && !ctx.hooks().instances[id].doing_action && !args.is_empty()
            {
                args[0] = value.clone();
            }
            let count = if kind == Dispatch::All || callback.accepted_args >= args.len() as i64 {
                args.len()
            } else if callback.accepted_args >= 0 {
                callback.accepted_args as usize
            } else {
                // PHP array_slice(..., 0, negative_length) omits trailing arguments.
                args.len()
                    .saturating_sub(callback.accepted_args.unsigned_abs() as usize)
            };
            let result = (callback.function)(ctx, &args[..count]);
            if kind != Dispatch::All {
                value = result;
            }
        }
        let frame = &mut ctx.hooks().instances[id].iterations[level];
        frame.index = frame.index.saturating_add(1);
    }
    let hook = &mut ctx.hooks().instances[id];
    hook.iterations.pop();
    if kind == Dispatch::Action && hook.iterations.is_empty() {
        hook.doing_action = false;
    }
    value
}
