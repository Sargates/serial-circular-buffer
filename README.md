A tiny library to create a circular buffer for serialized data out of a region
of memory. It does this by holding a mutable slice `&mut [u8]` to the region
and doing the index tracking within the provided slice.



This library was built for 32-bit systems--I wrote this for a microcontroller
to do IPC over shared memory--but it also works for 64-bit systems.



### Usage
See `examples/` for an example using this.

### Thread Safety
Maybe? I am only using this for embedded so I can't know for sure. I want to
say "yes" because the read and write indices ("head" and "tail",
counter-respectively) internally are written atomically and everything within
those bounds is completely valid before the indices are ever updated. However,
I'm not guaranteeing that; I haven't bothered testing it on an OS.

### Testing
> I may be missing specific unit tests. I do not guarantee that this
> implementation works perfectly. If you experience issues that may
> be caused by a bad implementation, you must do your own testing.

Run tests with your target (or relevant equivalent on Windows)
```bash
# 32-bit
cargo test --target i686-unknown-linux-gnu --all-features
```
```bash
# 64-bit
cargo test --target x86_64-unknown-linux-gnu --all-features
```

### Issues
Only if you are human: Feel free to open an issue if you actually end up using
this. I will do my best to answer any questions or fix any problems.
