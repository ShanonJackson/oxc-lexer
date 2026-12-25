//! The steps must jump, not call: a file of any length has to get by with the same small stack.
use oxc_lexer::{LexOptions, Lexer, PAD, Tokens};
use threaded::tail::Tail;
use threaded::tape::{Out, Tape};

/// Parses `text` repeated `n` times on a stack of 64 KB. A frame of 16 bytes per event would be too much.
fn parse(text: &str, n: usize) {
    let mut src = text.repeat(n).into_bytes();
    let len = src.len();
    src.resize(len + PAD, 0);
    let mut tokens = Tokens::new();
    Lexer::new().lex(&src, len, LexOptions::default(), &mut tokens);
    struct Shared<'a>(Tape<'a>);
    // SAFETY: the thread only reads, and this one waits for it.
    unsafe impl Sync for Shared<'_> {}
    let tape = Shared(Tape::new(&src, &tokens, false));
    std::thread::scope(|s| {
        let tape = &tape;
        let run = move || Tail::default().parse(&tape.0, &mut Out::default());
        let done = std::thread::Builder::new().stack_size(64 * 1024).spawn_scoped(s, run).unwrap().join().unwrap();
        assert_eq!(done, Ok(()), "{text}");
    });
}

#[test]
fn steps_leave_nothing_on_the_stack() {
    // Together these take every step but `wrong`, which no legal program takes. A new step needs a program here;
    // `tools/steps_taken.py` tells whether it is taken.
    for text in [
        "a;", "a.b;", "f(a,b);", "{a}", "a=>{};", "if(a){b}else c;", "[a,{b:c}];", "!a||b;", "a\n", "var a=1,b\n", "let {a}=b,c=d;", "return_:a;",
        "a=b?c:d;", "a[b]=c;", "a[b].c=d++;", "(a.b)=c;", "a&&b|c^d&e==f<g<<h+i*j**k;", "a*b+c<<d<e==f&g^h|i&&j||k;", "(a,b);", "(a,b)=>c;",
        "(a=1)=>{b};", "()=>a;", "async(a);", "new a(b).c;", "a?.b?.(c)?.[d];", "a`b`;", "a`b${c}d`;", "f()`b`;", "f()\na;", "f()\n`b`;",
        "[,a,...b,];", "f(...a,);", "f();", "a[b,c];", "a,b;", "function f(a){return a}", "function f(){return}", "function f(){return a\n}",
        "x=function(){throw a};", "for(a of b)c;", "for(;;)break;", "while(a)continue;", "do a;while(b);", "with(a)b;",
        "switch(a){case b:c;default:d}", "try{a}catch(b){c}finally{d}", "a++\nb--\n", "-a;", "+a\n", "a\n++b\n", "({a,b(){},...c});", "({a:b,c});",
        "x={a};", "debugger;", ";", "class a{b(){}}", "a??b??c|d;", "(a||b)??c;", "a?.b;", "a?.b.c;", "a?.[b]+c;", "a?.b?.c**d;", "a?.b\n",
        "(a.b)++;", "a[b]--;", "f(a=>b,c=>{d});", "async a=>await b;", "async(a,b)=>{await a};", "function* f(){a=>b;yield}", "a:{b}",
        "a:function f(){}", "if(a)function f(){}", "if(a)b;else function f(){}", "import(a);", "f(a?.b,c??d);", "[a,b]=c;", "({a,b:c}=d);",
        "([a])=>b;", "({a})=>b;", "a in b;", "for(a in b);", "for(a=(b in c);;);", "let=a;", "yield_\n", "a:b;", "/a/;", "var a;", "a*b/c;",
        "f(a||b&&c==d);", "a/**/=>b;", "(a,)=>b;", "(a,...b)=>c;", "a \n", "var a=1 \n", "var a=f()\nb;", "[f()`a`];", "class a{b=c()\nd}",
        "new a(b)\nc;", "new {a}.b;", "var [a]=b;", "x=y=>({z});", "f()[a](b);", "f().a=b;",
    ] {
        parse(text, 50_000);
    }
}
