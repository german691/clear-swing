# Clear Swing

A mod for [Horizon](https://github.com/horizon-rust/horizon) (Minecraft 26.4.1). Grass and flowers no longer get in the way:

- With something in hand, the crosshair goes through them: hit the mob, or use the block behind.
- With an empty hand or shears, they behave as usual.
- Hoes, shovels and placed blocks clear the plant first and drop it.

**Build:** `cargo horizon-mod build --wasm`

**Install:** copy `target/horizon-mod/clear_swing.hmod` to the `horizon-mods` folder of your game, add the line `mod.clear_swing:true` to `horizon-mods.txt` next to it, and restart.
