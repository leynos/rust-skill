//! Kani harness structure reference.
//!
//! Demonstrates the four-phase harness pattern (setup; nondeterministic
//! population; precondition enforcement; invariant assertion) plus helper
//! conventions. These schematic snippets omit the production Graph API and
//! must be adapted to it before running. Harnesses are gated behind
//! `#[cfg(kani)]` and executed via `cargo kani`.
//!
//! The committed `kani-harness-example/` fixture compiles this file as an
//! ordinary library and runs three controls for `assert_no_link` against a
//! stand-in graph:
//! `cargo test --manifest-path kani-harness-example/Cargo.toml`.
//!
//! Pairs with `skills/kani/SKILL.md` and
//! `skills/kani/references/harness-examples.md`.

// ---------------------------------------------------------------------------
// Cargo.toml: declare kani as a valid cfg
// ---------------------------------------------------------------------------
//
// [lints.rust]
// unexpected_cfgs = { level = "warn", check-cfg = ["cfg(kani)"] }

// ---------------------------------------------------------------------------
// Module declaration: conditionally compile the harness module
// ---------------------------------------------------------------------------
//
// In src/graph/mod.rs:
//
// #[cfg(kani)]
// mod kani_proofs;

// ---------------------------------------------------------------------------
// Makefile targets
// ---------------------------------------------------------------------------
//
// kani: ## Run practical Kani harnesses (fast feedback)
//     cargo kani -p my-crate --default-unwind 4 \
//         --harness verify_bidirectional_smoke_2_nodes
//     cargo kani -p my-crate --default-unwind 4 \
//         --harness verify_reverse_edge_reconciliation_2_nodes
//
// kani-full: ## Run all Kani harnesses (slow, nightly CI)
//     cargo kani -p my-crate --default-unwind 10

// ---------------------------------------------------------------------------
// Harness: deterministic smoke test
// ---------------------------------------------------------------------------

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(4)]
fn verify_bidirectional_smoke_2_nodes() {
    // Phase 1: Deterministic setup
    let mut graph = Graph::with_capacity(2);

    graph
        .insert_first(NodeContext { node: 0 })
        .expect("insert node 0");
    graph
        .attach_node(NodeContext { node: 1 })
        .expect("attach node 1");

    // Phase 2: Deterministic edge population
    add_bidirectional_edge(&mut graph, 0, 1);

    // Phase 3: No assumptions needed (deterministic setup)

    // Phase 4: Assert the invariant
    kani::assert(
        is_bidirectional(&graph),
        "bidirectional invariant violated in smoke harness",
    );
}

// ---------------------------------------------------------------------------
// Harness: nondeterministic reconciliation
// ---------------------------------------------------------------------------

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(4)]
fn verify_reverse_edge_reconciliation_2_nodes() {
    // Phase 1: Deterministic setup
    let mut graph = Graph::with_capacity(2);

    graph
        .insert_first(NodeContext { node: 0 })
        .expect("insert node 0");
    graph
        .attach_node(NodeContext { node: 1 })
        .expect("attach node 1");

    // Phase 2: Nondeterministic population
    let should_link = kani::any::<bool>();
    if should_link {
        add_edge_if_missing(&mut graph, 0, 1);

        // Phase 3: Exercise production reconciliation code
        let added = ensure_reverse_edge(&mut graph, 0, 1);
        kani::assert(added, "expected reverse edge to be inserted");
    }
    kani::cover!(should_link, "linked path is reachable");

    // Phase 4: Assert the invariant
    kani::assert(
        is_bidirectional(&graph),
        "bidirectional invariant violated after reconciliation",
    );
}

// ---------------------------------------------------------------------------
// Harness: eviction and deferred cleanup
// ---------------------------------------------------------------------------

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(10)]
fn verify_eviction_deferred_cleanup() {
    // Phase 1: Setup (4-node graph, single capacity slot)
    let mut graph = setup_eviction_test_graph();

    // Phase 2: Seed node 1 at capacity
    add_edge_if_missing(&mut graph, 1, 2);
    add_edge_if_missing(&mut graph, 2, 1);

    // Phase 3: New node 3 links to candidate node 1, evicting node 2.
    apply_commit_updates(&mut graph, /* new_node */ 3, /* candidates */ &[1])
        .expect("commit-path updates must succeed");

    // Phase 4: Assert invariants (both positive and negative)
    kani::assert(
        is_bidirectional(&graph),
        "bidirectional invariant violated after eviction and deferred cleanup",
    );
    assert_link(&graph, 1, 3, "node 1 should link to node 3 after eviction");
    assert_no_link(&graph, 2, 1, "deferred cleanup should remove node 2's stale edge");
}

// ---------------------------------------------------------------------------
// Helper functions (gated behind #[cfg(kani)])
// ---------------------------------------------------------------------------

#[cfg(kani)]
fn setup_eviction_test_graph() -> Graph {
    let mut graph = Graph::with_capacity(4);
    graph.insert_first(NodeContext { node: 0 }).expect("insert node 0");
    graph.attach_node(NodeContext { node: 1 }).expect("attach node 1");
    graph.attach_node(NodeContext { node: 2 }).expect("attach node 2");
    graph.attach_node(NodeContext { node: 3 }).expect("attach node 3");
    graph
}

#[cfg(kani)]
fn assert_link(graph: &Graph, src: usize, dst: usize, message: &str) {
    let has_link = graph
        .node(src)
        .map(|n| n.neighbours().contains(&dst))
        .unwrap_or(false);
    kani::assert(has_link, message);
}

#[cfg(any(kani, test))]
fn assert_no_link(graph: &Graph, src: usize, dst: usize, message: &str) {
    match graph.node(src) {
        Some(node) => kani::assert(!node.neighbours().contains(&dst), message),
        None => kani::assert(false, "source node must exist"),
    }
}

// `assert_no_link` has committed ordinary-Rust controls in the
// `kani-harness-example/` fixture: the valid graph passes; retaining edge
// 2 -> 1 fails the edge assertion; a missing source node fails the
// source-existence assertion. An earlier invariant failure must not mask the
// helper's own obligation.
// Required symbolic cover conditions must separately report SATISFIED.

#[cfg(kani)]
fn add_bidirectional_edge(graph: &mut Graph, origin: usize, target: usize) {
    add_edge_if_missing(graph, origin, target);
    add_edge_if_missing(graph, target, origin);
}

// ---------------------------------------------------------------------------
// Committed ordinary-Rust controls for `assert_no_link`
// ---------------------------------------------------------------------------
//
// The `kani-harness-example/` fixture compiles this file as an ordinary
// library so `cargo test` can exercise the helper without the Kani
// toolchain. The stand-in graph below mirrors only the surface the helper
// uses; it is not a model of the production graph API.

#[cfg(test)]
mod kani {
    //! Minimal stand-in for the `kani` crate used by the test build.

    /// Fails the current test when `condition` is false.
    pub fn assert(condition: bool, message: &str) {
        assert!(condition, "{message}");
    }
}

#[cfg(test)]
#[derive(Default)]
struct Node {
    neighbours: Vec<usize>,
}

#[cfg(test)]
impl Node {
    /// Returns the stand-in node's outgoing neighbours.
    fn neighbours(&self) -> &[usize] {
        &self.neighbours
    }
}

#[cfg(test)]
#[derive(Default)]
struct Graph {
    nodes: Vec<Option<Node>>,
}

#[cfg(test)]
impl Graph {
    /// Returns the stand-in node at `index`, if the test graph has one.
    fn node(&self, index: usize) -> Option<&Node> {
        self.nodes.get(index).and_then(Option::as_ref)
    }
}

/// Exercises the branch semantics of `assert_no_link`.
///
/// The three controls cover a valid graph, a retained stale edge and a
/// missing source node. They run as ordinary Rust tests against the stand-in
/// graph above; they are not Kani proofs.
#[cfg(test)]
mod tests {
    use super::{assert_no_link, Graph, Node};

    fn graph_with_edges(node_count: usize, edges: &[(usize, usize)]) -> Graph {
        let mut graph = Graph {
            nodes: (0..node_count).map(|_| Some(Node::default())).collect(),
        };
        for &(src, dst) in edges {
            graph.nodes[src]
                .as_mut()
                .expect("test graph source node")
                .neighbours
                .push(dst);
        }
        graph
    }

    fn panic_message(result: std::thread::Result<()>) -> String {
        let payload = result.expect_err("expected the helper's obligation to fail");
        payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| payload.downcast_ref::<&str>().map(|text| (*text).to_owned()))
            .expect("panic payload should carry a string message")
    }

    #[test]
    fn valid_graph_satisfies_the_no_link_obligation() {
        let graph = graph_with_edges(2, &[(0, 1)]);
        assert_no_link(&graph, 0, 2, "node 0 should have no edge to 2");
    }

    #[test]
    fn retained_stale_edge_fails_the_edge_obligation() {
        let graph = graph_with_edges(3, &[(2, 1)]);
        let message = panic_message(std::panic::catch_unwind(|| {
            assert_no_link(&graph, 2, 1, "stale edge 2 -> 1 must be removed");
        }));
        assert!(message.contains("stale edge 2 -> 1 must be removed"));
    }

    #[test]
    fn missing_source_fails_the_existence_obligation() {
        let graph = graph_with_edges(2, &[]);
        let message = panic_message(std::panic::catch_unwind(|| {
            assert_no_link(&graph, 9, 1, "node 9 should exist");
        }));
        assert!(message.contains("source node must exist"));
    }
}
