This library was built for 32-bit systems--I wrote this for a microcontroller
--but it also works for 64-bit systems (all tests and examples pass).

### Usage
See `examples/` for an example using this.

### Thread Safety
Maybe? I'm only using this in embedded so can't know for sure. I would say
"yes" because the read and write indices ("head" and "tail",
counter-respectively) internally are written atomically and everything within
those bounds is completely valid before the indices are ever updated. However,
I'm not guaranteeing that; I haven't bothered testing it on an OS.

### Testing
> #### Warning:
> I may be missing specific unit tests. I do not guarantee that this
> implementation works perfectly. If you experience issues that may be caused
> by a bad implementation, you must do your own testing.

Run tests with your target (or relevant equivalent on Windows)
```bash
# 32-bit
RUSTFLAGS=-Awarnings cargo test --target i686-unknown-linux-gnu
```
```bash
# 64-bit
RUSTFLAGS=-Awarnings cargo test --target x86_64-unknown-linux-gnu
```

### Issues
Only if you are human: Feel free to open an issue if you actually end up using
this. I will do my best to answer any questions.
