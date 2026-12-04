# Kani harness examples

Three schematic harnesses, with the four-phase pattern flagged. They target a
graph with bidirectional links; the same shape transfers to any data structure
that maintains a paired invariant.

## Smoke test (deterministic)

A deterministic smoke test is the first thing to write for a new harness. It
exercises the production code on a known input and proves that the harness,
helpers, and `is_bidirectional` predicate agree before any symbolic exploration
is added.

```rust
#[cfg(kani)]
#[kani::proof]
#[kani::unwind(4)]
fn verify_bidirectional_smoke_2_nodes() {
    // Phase 1: deterministic setup.
    let mut graph = Graph::with_capacity(2);
    graph.insert_first(NodeContext { node: 0 }).expect("insert");
    graph.attach_node(NodeContext { node: 1 }).expect("attach");

    // Phase 2: deterministic population (no kani::any here).
    add_bidirectional_edge(&mut graph, 0, 1);

    // Phase 3: no assumptions needed; setup is fully concrete.

    // Phase 4: assert.
    kani::assert(is_bidirectional(&graph), "invariant violated");
}
```

## Reconciliation (nondeterministic)

This harness adds a single nondeterministic decision (whether to seed the
forward edge), then drives the real production reconciliation function and
asserts the invariant.

```rust
#[cfg(kani)]
#[kani::proof]
#[kani::unwind(4)]
fn verify_reverse_edge_reconciliation_2_nodes() {
    let mut graph = Graph::with_capacity(2);
    graph.insert_first(NodeContext { node: 0 }).expect("insert");
    graph.attach_node(NodeContext { node: 1 }).expect("attach");

    let should_link = kani::any::<bool>();
    if should_link {
        add_edge_if_missing(&mut graph, 0, 1);
        let added = ensure_reverse_edge(&mut graph, 0, 1);
        kani::assert(added, "expected reverse edge to be inserted");
    }
    kani::cover!(should_link, "linked path is reachable");

    kani::assert(is_bidirectional(&graph), "invariant violated");
}
```

## Eviction cascade

A more involved harness that drives a commit-path routine which can evict an
existing edge and trigger a deferred clean-up. Verifies a positive invariant
(new edge exists) and a negative one (the evicted edge is gone) on the same
final state.

```rust
#[cfg(kani)]
#[kani::proof]
#[kani::unwind(10)]
fn verify_eviction_deferred_cleanup() {
    let mut graph = setup_eviction_test_graph();

    // Seed node 1 at capacity with node 2.
    add_edge_if_missing(&mut graph, 1, 2);
    add_edge_if_missing(&mut graph, 2, 1);

    // Apply an update: new node 3 links to candidate node 1. This must
    // evict node 2 and stage cleanup of node 2's stale forward edge.
    apply_commit_updates(&mut graph, /* new_node */ 3, /* candidates */ &[1])
        .expect("commit-path updates must succeed");

    kani::assert(is_bidirectional(&graph), "invariant violated");
    assert_link(&graph, 1, 3, "node 1 should link to node 3 after eviction");
    assert_no_link(&graph, 2, 1, "deferred cleanup should remove the stale edge");
}
```

## Helper patterns

Keep helpers in the same `#[cfg(kani)]` module as the harnesses. They should be
small and named after the production assertion they paraphrase:

```rust
#[cfg(kani)]
fn assert_link(graph: &Graph, src: usize, dst: usize, msg: &str) {
    let has = graph
        .node(src)
        .map(|n| n.neighbours().contains(&dst))
        .unwrap_or(false);
    kani::assert(has, msg);
}

#[cfg(any(kani, test))]
fn assert_no_link(graph: &Graph, src: usize, dst: usize, msg: &str) {
    match graph.node(src) {
        Some(node) => kani::assert(!node.neighbours().contains(&dst), msg),
        None => kani::assert(false, "source node must exist"),
    }
}
```

The `test` arm exists so the committed
[`kani-harness-example/`](kani-harness-example/Cargo.toml) fixture can compile
`assert_no_link` in an ordinary test build with a stand-in graph. Run it with
`cargo test --manifest-path kani-harness-example/Cargo.toml`; `make test` also
runs it through `make test-examples`.

Bundle multi-step setup behind a helper too. `setup_eviction_test_graph` above
hides the four-node, single-level construction so the harness body reads as the
scenario, not the bookkeeping.

These snippets omit the production graph definitions. Adapt them to a real
transition and run that implementation before claiming its behaviour. In the
eviction scenario above, node 3 is the new node and node 1 must acquire its
reverse link; keep those identities consistent with the production API.

## Challenge the example's claim

Exercise `assert_no_link` directly on the valid graph, then separately retain a
stale edge and remove the source node. The stale-edge case must fail the edge
obligation; the missing-source case must fail the existence obligation. The
committed `kani-harness-example/` fixture runs these three controls. Test the
helper directly so an earlier bidirectional check cannot mask which obligation
failed. Checking only `!has_link` cannot distinguish successful cleanup from
deleting the node. An unrelated panic or compilation failure is not evidence
that the intended assertion detected either defect.

For symbolic paths, list required cover names and require `SATISFIED` for each.
A contradictory-assumption control must fail that acceptance check even if the
ordinary assertions pass vacuously. The
[Kani result reference](https://model-checking.github.io/kani/verification-results.html)
shows that overall success can coexist with zero satisfied covers.
