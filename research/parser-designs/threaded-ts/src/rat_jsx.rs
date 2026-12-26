// JSX elements: steps of rat.rs. Tags and children are so regular that what comes next is asked by kind and not through a table.

/// `<` of an element or a fragment at `p`.
step!(jsx, z => {
    open!(z, T_ATTR, z.p);
    let i = z.p + 1;
    let k = kind!(z, i);
    if k == Gt {
        role!(z, i) = JSX_GT;
        children!(z, i + 1)
    }
    if unlikely(!is!(k, NAMED)) {
        bad!(z, i)
    }
    role!(z, i) = JSX_NAME;
    let mut q = i + 1;
    if unlikely(matches!(kind!(z, q), Dot | Colon | Lt)) {
        z.tab = z.up;
        let ctx = ctx!(z);
        q = call!(z, jsx_tag(i, ctx));
        z.tab = T_ATTR.as_ptr();
    }
    attributes!(z, q)
});
/// The element that ends with `p`.
step!(jsx_end, z => {
    let open = pos!(z.fp);
    role!(z, z.p) = CLOSE;
    put!(z, open, z.p);
    put!(z, z.p, open);
    shut!(z);
    let i = z.p + 1;
    if z.tab == T_CHILD.as_ptr() {
        children!(z, i)
    }
    if z.tab == T_ATTR.as_ptr() {
        attributes!(z, i)
    }
    if unlikely(z.tab == T_ELEMENT.as_ptr()) {
        return i;
    }
    if (*z.s()).ts {
        // For TypeScript an element is more than an operand.
        tail!(z, i)
    }
    from_token!(z, i);
    after!(z)
});
/// `}` of `a={b}` and `{...a}`.
step!(jsx_value_end, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    shut!(z);
    let i = z.p + 1;
    attributes!(z, i)
});
/// `}` behind a child.
step!(jsx_child_end, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    shut!(z);
    let i = z.p + 1;
    children!(z, i)
});
step!(jsx_comma, z => {
    if kind!(z, pos!(z.fp) + 1) == Ellipsis {
        bad!(z, z.p)
    }
    go!(z, comma_seq)
});
/// Only their addresses matter: what is around a value or an element.
static T_ATTR: [F; 1] = [F(wrong)];
static T_CHILD: [F; 2] = [F(wrong); 2];
/// Around an element that is read on its own.
static T_ELEMENT: T = WRONG;
static T_ATTR_VALUE: T = starting(with(with(WRONG, c::COMMA, F(jsx_comma)), c::RC, F(jsx_value_end)), c::SPREAD, F(spread));
static T_CHILD_VALUE: T = starting(with(with(WRONG, c::COMMA, F(jsx_comma)), c::RC, F(jsx_child_end)), c::SPREAD, F(spread));

impl Rat {
    /// `a.b`, `a:b`, `a<T>` behind `<`.
    #[inline(never)]
    fn jsx_tag(&mut self, p: usize, ctx: u32) -> usize {
        let q = self.jsx_name(p, JSX_NAME);
        if k!(self, q) == Lt { self.targs(q, ctx) } else { q }
    }
    /// An element behind `new`, without what may follow it.
    #[cold]
    fn element(&mut self, p: usize, ctx: u32) -> usize {
        unsafe { self.expression(p, &T_ELEMENT, LV_UNIT, ctx) }
    }
}
