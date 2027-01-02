//! What the paper told its template: the arguments of `#show: paper.with(…)`,
//! `#show: doc => paper(…, doc)`, `#paper(…)[…]` or `#maketitle(…)`.
//!
//! Every call of a user-defined function passes through [`observe`]. A call
//! that gets the marked body, or that names both a title and its authors, is
//! written to the compiler's sink as a value and read back by [`found`].

use comemo::TrackedMut;
use ecow::EcoVec;
use typst::diag::SourceResult;
use typst::engine::Sink;
use typst::foundations::{
    array, Args, Content, Dict, Func, IntoValue, SequenceElem, Str, StyledElem, Styles, Value,
};
use typst::introspection::MetadataElem;

use super::words::{self, Role};
use crate::engine::BODY_START;

const TAG: &str = "byetex-call";

/// A call that may carry the title page.
#[derive(Debug, Clone)]
pub struct Call {
    pub name: String,
    /// Arguments by name; positional ones get the name of their parameter.
    pub args: Vec<(String, Value)>,
    /// Whether the text of the paper was passed to it.
    pub has_body: bool,
}

/// Notes the call if it is of interest.
pub fn observe(func: &Func, args: &Args, sink: &mut TrackedMut<Sink>) {
    if args.items.len() < 2 && !func.name().is_some_and(is_title_word) {
        return;
    }
    let has_body = args.items.iter().any(|arg| match &arg.value.v {
        Value::Content(content) => starts_with_marker(content, 0),
        _ => false,
    });
    let positional: Vec<_> = func.params().filter(|p| p.positional()).collect();
    // `..authors` takes all that are left.
    let rest = positional
        .iter()
        .find(|p| p.variadic())
        .and_then(|p| p.name().map(str::to_string))
        .filter(|n| matches!(words::role(n), Some(Role::Authors | Role::Affiliations)));
    let mut names = positional
        .iter()
        .filter_map(|p| p.name().map(str::to_string))
        .collect::<Vec<_>>()
        .into_iter();
    let mut last = String::new();
    let mut named = Dict::new();
    let mut roles = Vec::new();
    let mut nested = Vec::new();
    for (i, arg) in args.items.iter().enumerate() {
        let name = match &arg.name {
            Some(name) => name.to_string(),
            None if rest.as_ref() == Some(&last) => last.clone(),
            None => names.next().unwrap_or_else(|| format!("{i}")),
        };
        if matches!(&arg.value.v, Value::Content(c) if starts_with_marker(c, 0)) {
            continue;
        }
        // `metadata: (title: …, authors: …)`.
        // `data: (title: …)` is no date, whatever it says in Italian.
        let role = words::role(&name).filter(|r| *r != Role::Date);
        if let (None, Value::Dict(inner)) = (role, &arg.value.v) {
            if titled(&name, inner, &mut nested, if has_body { 0 } else { DEEP }) {
                continue;
            }
        }
        // `title: none` is a template that waits for its title.
        if !matches!(arg.value.v, Value::None | Value::Auto) {
            roles.extend(words::role(&name));
        }
        if arg.name.is_none() {
            last = name.clone();
        }
        if arg.name.is_none() && rest.as_ref() == Some(&name) {
            let mut all = match named.get(&name) {
                Ok(Value::Array(all)) => all.clone(),
                _ => array![],
            };
            all.push(arg.value.v.clone());
            named.insert(Str::from(name), all.into_value());
            continue;
        }
        // The last one wins, as in Typst.
        named.insert(Str::from(name), arg.value.v.clone());
    }
    // What the call itself says comes first, then what stands beside the
    // authors: `meta: (title: …, authors: …), venue: (title: …)`.
    let authors = |d: &Dict| d.iter().any(|(k, _)| words::role(k) == Some(Role::Authors));
    nested.sort_by_key(|d| !authors(d));
    for inner in &nested {
        let own = roles.clone();
        for (key, value) in inner.iter() {
            if matches!(value, Value::None | Value::Auto) {
                continue;
            }
            let role = words::role(key);
            if role.is_none_or(|r| !own.contains(&r)) && !(role.is_none() && named.contains(key)) {
                roles.extend(role);
                named.insert(key.clone(), value.clone());
            }
        }
    }
    let has = |role| roles.contains(&role);
    let title_page = has(Role::Title)
        && has(Role::Authors)
        && (func.name().is_some_and(is_title_word)
            || [Role::Abstract, Role::Affiliations, Role::Keywords]
                .into_iter()
                .any(has));
    if named.is_empty() || !(has_body || title_page) {
        return;
    }
    let name = func.name().unwrap_or_default();
    sink.value(
        array![TAG, name, has_body, named].into_value(),
        None::<Styles>,
    );
}

/// Levels of records within records that are looked into.
const DEEP: usize = 3;

/// Finds the records that hold the paper's title and its authors, however deep:
/// `meta: (layout: (institute: …), data: (title: …, authors: …))`. What stands
/// beside them comes after them.
fn titled(name: &str, dict: &Dict, out: &mut Vec<Dict>, depth: usize) -> bool {
    let role = |k: &Str| words::role(k);
    let given = |v: &Value| !matches!(v, Value::None | Value::Auto);
    let has = |r: Role| dict.iter().any(|(k, v)| role(k) == Some(r) && given(v));
    let (authors, title) = (has(Role::Authors), has(Role::Title));
    // `event: (title: …)` is not the title of the paper.
    let event = super::data::event_field(name).is_some();
    if authors || title && !event {
        out.push(dict.clone());
        return true;
    }
    if depth >= DEEP || event || words::is_helper(name) {
        return false;
    }
    let inner = |(key, value): (&Str, &Value)| match value {
        Value::Dict(inner) if role(key).is_none() => Some((key.to_string(), inner.clone())),
        _ => None,
    };
    let all: Vec<(String, Dict)> = dict.iter().filter_map(inner).collect();
    let holds: Vec<bool> = all
        .iter()
        .map(|(key, inner)| titled(key, inner, out, depth + 1))
        .collect();
    if !holds.contains(&true) {
        return false;
    }
    for ((key, inner), holds) in all.into_iter().zip(holds) {
        let fits = super::data::event_field(&key).is_none() && !words::is_helper(&key);
        if !holds && fits {
            out.push(inner);
        }
    }
    true
}

/// Whether a function's name says that it prints a title page.
fn is_title_word(name: &str) -> bool {
    let name = name.to_lowercase();
    [
        "title",
        "titel",
        "titre",
        "front",
        "paper",
        "article",
        "template",
        "cover",
        "project",
        "preamble",
        "conf",
        "manuscript",
    ]
    .iter()
    .any(|w| name.contains(w))
}

/// Whether some content is the paper's text: the marker comes first in it.
fn starts_with_marker(content: &Content, depth: usize) -> bool {
    if depth > 24 {
        return false;
    }
    if let Some(meta) = content.to_packed::<MetadataElem>() {
        return matches!(&meta.value, Value::Str(s) if s.as_str() == BODY_START);
    }
    if let Some(styled) = content.to_packed::<StyledElem>() {
        return starts_with_marker(&styled.child, depth + 1);
    }
    if let Some(sequence) = content.to_packed::<SequenceElem>() {
        return sequence
            .children
            .iter()
            .take(6)
            .any(|child| starts_with_marker(child, depth + 1));
    }
    false
}

/// The calls noted while the paper was evaluated, the most telling one first.
pub fn found(values: EcoVec<(Value, Option<Styles>)>) -> Vec<Call> {
    let mut calls: Vec<(usize, Call)> = Vec::new();
    for (value, _) in values {
        let Value::Array(array) = value else { continue };
        let parts = array.as_slice();
        let [Value::Str(tag), Value::Str(name), Value::Bool(has_body), Value::Dict(args)] = parts
        else {
            continue;
        };
        if tag.as_str() != TAG {
            continue;
        }
        let args: Vec<(String, Value)> = args
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect();
        let mut roles: Vec<Role> = args.iter().filter_map(|(k, _)| words::role(k)).collect();
        roles.sort_by_key(|r| *r as u8);
        roles.dedup();
        let score =
            roles.len() + usize::from(roles.contains(&Role::Title)) * 4 + usize::from(*has_body);
        calls.push((
            score,
            Call {
                name: name.to_string(),
                args,
                has_body: *has_body,
            },
        ));
    }
    calls.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    calls.into_iter().map(|(_, call)| call).collect()
}

/// Calls through to the interpreter.
#[allow(clippy::too_many_arguments)]
pub fn eval_closure(
    func: &Func,
    closure: &typst::utils::LazyHash<typst::foundations::Closure>,
    world: comemo::Tracked<dyn typst::World + '_>,
    library: &typst::utils::LazyHash<typst::Library>,
    introspector: comemo::Tracked<dyn typst::introspection::Introspector + '_>,
    traced: comemo::Tracked<typst::engine::Traced>,
    mut sink: TrackedMut<Sink>,
    route: comemo::Tracked<typst::engine::Route>,
    context: comemo::Tracked<typst::foundations::Context>,
    args: Args,
) -> SourceResult<Value> {
    observe(func, &args, &mut sink);
    typst_eval::eval_closure(
        func,
        closure,
        world,
        library,
        introspector,
        traced,
        sink,
        route,
        context,
        args,
    )
}
