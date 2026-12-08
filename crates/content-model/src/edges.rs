//! Merges `leads_to` and `caused_by` into one list of edges
//! (docs/data-map.md#edges).

use std::collections::HashSet;

use indexmap::IndexMap;

use crate::diagnostic::Diagnostic;
use crate::graph::{Edge, Strength};
use crate::read::{RawEdge, RawNode};
use crate::suggest::did_you_mean;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dir {
    LeadsTo,
    CausedBy,
}

impl Dir {
    fn field(self) -> &'static str {
        match self {
            Dir::LeadsTo => "leads_to",
            Dir::CausedBy => "caused_by",
        }
    }
}

/// One edge as written in one file.
struct Written<'a> {
    dir: Dir,
    path: &'a str,
    raw: &'a RawEdge,
}

/// Merges every node's edges. Edges to unknown nodes are reported and
/// dropped. Order: the first file and line that mention each edge.
pub(crate) fn merge(nodes: &[RawNode], diags: &mut Vec<Diagnostic>) -> Vec<Edge> {
    let ids: HashSet<&str> = nodes.iter().map(|n| n.id.value.as_str()).collect();
    let mut groups: IndexMap<(&str, &str), Vec<Written>> = IndexMap::new();
    for n in nodes {
        let this = n.id.value.as_str();
        let lists = [(Dir::LeadsTo, &n.leads_to), (Dir::CausedBy, &n.caused_by)];
        for (dir, list) in lists {
            for raw in list.iter() {
                let other = raw.target.as_str();
                let field = dir.field();
                if !ids.contains(other) {
                    diags.push(
                        Diagnostic::error(&n.path, raw.line, format!("`{field}` points to `{other}`, which doesn't exist."))
                            .with_suggestion(did_you_mean(other, ids.iter().copied())),
                    );
                    continue;
                }
                if other == this {
                    diags.push(Diagnostic::warning(
                        &n.path,
                        raw.line,
                        format!("`{field}` points to this node itself, so it is ignored."),
                    ));
                    continue;
                }
                let key = if dir == Dir::LeadsTo { (this, other) } else { (other, this) };
                groups.entry(key).or_default().push(Written { dir, path: &n.path, raw });
            }
        }
    }
    groups.into_iter().map(|((source, target), written)| merge_one(source, target, &written, diags)).collect()
}

/// Merges every mention of one edge. The first `leads_to` mention wins over
/// the first `caused_by` one; later mentions in the same list are ignored.
fn merge_one(source: &str, target: &str, written: &[Written], diags: &mut Vec<Diagnostic>) -> Edge {
    let mut lead: Option<&Written> = None;
    let mut caused: Option<&Written> = None;
    for w in written {
        let slot = if w.dir == Dir::LeadsTo { &mut lead } else { &mut caused };
        if slot.is_some() {
            diags.push(Diagnostic::warning(
                w.path,
                w.raw.line,
                format!("`{}` lists `{}` more than once. Only the first one is used.", w.dir.field(), w.raw.target),
            ));
        } else {
            *slot = Some(w);
        }
    }
    let (label, strength) = match (lead, caused) {
        (Some(l), Some(c)) => {
            if let (Some(a), Some(b)) = (&l.raw.label, &c.raw.label)
                && a != b {
                    diags.push(conflict(l, c, "label", a, b));
                }
            if let (Some(a), Some(b)) = (l.raw.strength, c.raw.strength)
                && a != b {
                    diags.push(conflict(l, c, "strength", strength_name(a), strength_name(b)));
                }
            (l.raw.label.clone().or_else(|| c.raw.label.clone()), l.raw.strength.or(c.raw.strength))
        }
        (Some(w), None) | (None, Some(w)) => (w.raw.label.clone(), w.raw.strength),
        (None, None) => unreachable!("every group has at least one mention"),
    };
    Edge { source: source.into(), target: target.into(), label, strength: strength.unwrap_or_default() }
}

/// A warning on the `caused_by` mention, which loses.
fn conflict(lead: &Written, caused: &Written, what: &str, kept: &str, lost: &str) -> Diagnostic {
    Diagnostic::warning(
        caused.path,
        caused.raw.line,
        format!(
            "This edge is also written in {} (as `leads_to`), with a different {what}: `{kept}` there, `{lost}` here. The `leads_to` {what}, `{kept}`, is used.",
            lead.path
        ),
    )
    .with_suggestion(Some(format!("Make the two match, or remove the {what} from one of them.")))
}

fn strength_name(s: Strength) -> &'static str {
    match s {
        Strength::Weak => "weak",
        Strength::Moderate => "moderate",
        Strength::Strong => "strong",
    }
}
