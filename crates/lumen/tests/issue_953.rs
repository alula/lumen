use lumen::{bytecode::Tier, Completion, Engine};

fn check(source: &str) {
    for tier in [Tier::Interp, Tier::Bytecode, Tier::Jit] {
        let mut engine = Engine::new();
        engine.set_tier(tier);
        engine.set_tier_threshold(0);
        match engine.eval(source, false).expect("parse") {
            Completion::Value(value) => assert_eq!(value, "passed", "{tier:?}"),
            Completion::Throw { name, message } => panic!("{tier:?}: {name}: {message}"),
        }
    }
}

#[test]
fn freeze_proxy_ignores_inherited_writable_getter() {
    check(
        r#"
        let t = {
            get x() {
                throw 1;
            },
        };
        let p = new Proxy(t, {});
        Object.defineProperty(Object.prototype, "writable", {
            configurable: true,
            get() {
                throw 2;
            },
        });
        let frozen = Object.freeze(p) === p && Object.isFrozen(t);
        let cleaned = Reflect.deleteProperty(Object.prototype, "writable");
        if (!cleaned || !frozen) throw new Error("expected frozen target");
        "passed"
        "#,
    );
}

#[test]
fn integrity_level_uses_internal_descriptors() {
    check(
        r#"
        function nullDesc(obj) {
            let d = Object.create(null);
            for (let k of Object.keys(obj)) d[k] = obj[k];
            return d;
        }
        let attrs = ["writable", "value", "get", "set", "enumerable", "configurable"];
        for (let attr of attrs) {
            Object.defineProperty(
                Object.prototype,
                attr,
                nullDesc({
                    configurable: true,
                    get() {
                        throw new Error("read " + attr);
                    },
                }),
            );
        }
        try {
            let o1 = { get a() { return 1; }, b: 2 };
            let o2 = { get a() { return 1; }, b: 2 };
            let o3 = { get a() { return 1; }, b: 2 };
            let o4 = { get a() { return 1; }, b: 2 };
            let o5 = { get a() { return 1; }, b: 2 };
            Object.freeze(new Proxy(o1, {}));
            Object.seal(new Proxy(o2, {}));
            Object.freeze(o3);
            Object.seal(o4);
            Object.freeze(new Proxy(new Proxy(o5, {}), {}));
            if (!Object.isFrozen(o1)) throw new Error("o1 not frozen");
            if (!Object.isSealed(o2)) throw new Error("o2 not sealed");
            if (!Object.isFrozen(o3)) throw new Error("o3 not frozen");
            if (!Object.isSealed(o4)) throw new Error("o4 not sealed");
            if (!Object.isFrozen(o5)) throw new Error("o5 not frozen");

            let seen = [];
            let o6 = { get a() { return 1; }, b: 2 };
            let p6 = new Proxy(o6, {
                defineProperty(target, key, desc) {
                    seen.push(key + ":" + Object.keys(desc).sort().join(","));
                    return Reflect.defineProperty(target, key, nullDesc(desc));
                },
            });
            Object.freeze(p6);
            if (seen.join("|") !== "a:configurable|b:configurable,writable") {
                throw new Error("unexpected trap descriptors: " + seen.join("|"));
            }
            if (!Object.isFrozen(o6)) throw new Error("o6 not frozen");
        } finally {
            for (let attr of attrs) {
                Reflect.deleteProperty(Object.prototype, attr);
            }
        }
        "passed"
        "#,
    );
}

#[test]
fn seal_skips_gopd_and_freeze_skips_missing_property() {
    check(
        r#"
        let sealCalls = [];
        let t1 = { a: 1, get b() { return 2; } };
        let p1 = new Proxy(t1, {
            getOwnPropertyDescriptor(target, key) {
                sealCalls.push("gopd:" + key);
                return Reflect.getOwnPropertyDescriptor(target, key);
            },
            defineProperty(target, key, desc) {
                sealCalls.push("def:" + key + ":" + Object.keys(desc).sort().join(","));
                return Reflect.defineProperty(target, key, desc);
            },
        });
        Object.seal(p1);
        if (sealCalls.join("|") !== "def:a:configurable|def:b:configurable") {
            throw new Error("seal calls: " + sealCalls.join("|"));
        }

        let freezeCalls = [];
        let t2 = { a: 1, b: 2 };
        let p2 = new Proxy(t2, {
            getOwnPropertyDescriptor(target, key) {
                freezeCalls.push("gopd:" + key);
                if (key === "a") delete target.b;
                return Reflect.getOwnPropertyDescriptor(target, key);
            },
            defineProperty(target, key, desc) {
                freezeCalls.push("def:" + key + ":" + Object.keys(desc).sort().join(","));
                return Reflect.defineProperty(target, key, desc);
            },
        });
        Object.freeze(p2);
        if (freezeCalls.join("|") !== "gopd:a|def:a:configurable,writable|gopd:b") {
            throw new Error("freeze calls: " + freezeCalls.join("|"));
        }
        if ("b" in t2 || !Object.isFrozen(t2)) {
            throw new Error("unexpected frozen state");
        }
        "passed"
        "#,
    );
}
