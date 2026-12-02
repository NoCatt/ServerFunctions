# NeinguarTag

small Northstar server plugin (rrplug v4) that lets a server-side Squirrel
script change the clan tag shown in front of a player's name — in real time.

## exposed function

```
SetPlayerTag(entity, "TAG")
```

call it on the SERVER VM. `entity` is the player entity, the tag is at most
15 characters.

how it works: the tag is written into `CClient::m_szClanTag` (survives
respawns) and `CPlayer::m_communityClanTag` (live entity), then the engine's
`cclient_setname` (engine.dll + 0x105ED0) is called, which re-broadcasts the
player info so clients see the new tag immediately instead of waiting for the
next round.

## build

```
cargo +stable-x86_64-pc-windows-gnu build --release
```

output: `target/x86_64-pc-windows-gnu/release/neinguar_server_function.dll`
