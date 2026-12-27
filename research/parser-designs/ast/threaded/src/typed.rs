// What only TypeScript and JSX have: steps of engine.rs.

/// Set in the position that a function gives for a statement: it has read the head of a namespace, and the brace is there. `Core::slot` is the node of the body.
pub(crate) const NAMESPACE: usize = 1 << 61;

step!(namespace_open, z => { bad!(z, z.p) });
step!(namespace_end, z => { bad!(z, z.p) });
step!(no_body, z => { bad!(z, z.p) });
step!(less, z => { bad!(z, z.p) });
step!(generic, z => { bad!(z, z.p) });
step!(as_type, z => { bad!(z, z.p) });
step!(non_null, z => { bad!(z, z.p) });
step!(jsx, z => { bad!(z, z.p) });
