//! small northstar server plugin: lets a squirrel script change the
//! clan tag shown in front of a player's name.
//!
//! exposed sqfunction: `SetPlayerTag(player, tag)` on the SERVER vm.

use core::ffi::c_char;

use rrplug::bindings::server::{client::CClient, cplayer::CPlayer};
use rrplug::offset_functions;
use rrplug::prelude::*;

offset_functions! {
    ENGINE_FUNCTIONS + EngineFunctions for WhichDll::Engine => {
        client_array = *mut CClient where offset(0x12A53F90);
        // CClient::SetPlayerName (engine.dll): writes the server name and
        // re-broadcasts the player info, which carries the clan tag
        cclient_setname = unsafe extern "C" fn(client: *mut CClient, name: *const c_char) where offset(0x105ED0);
    }
}

#[derive(Debug)]
pub struct TagPlugin;

impl Plugin for TagPlugin {
    const PLUGIN_INFO: PluginInfo = PluginInfo::new(
        c"Neinguar's small tag plugin", // name
        c"NeinTagPl",                   // log label, has to be 9 chars
        c"NeinguarTag",                 // dependency string other mods can use
        PluginContext::all(),
    );

    fn new(_reloaded: bool) -> Self {
        log::info!("tag plugin loaded");

        register_sq_functions(set_player_tag);

        Self {}
    }

    /// init the offset_functions struct, once per loaded dll
    fn on_dll_load(
        &self,
        _engine_data: Option<&EngineData>,
        dll_ptr: &DLLPointer,
        _engine_token: EngineToken,
    ) {
        unsafe { EngineFunctions::try_init(dll_ptr, &ENGINE_FUNCTIONS) };
    }
}

/// max tag length: the buffers are 16 bytes including the null terminator
const MAX_TAG_LEN: usize = 15;

/// writes a utf-8 string into a fixed size c_char buffer, null terminated
#[inline]
pub(crate) unsafe fn set_c_char_array<const U: usize>(buf: &mut [c_char; U], new: &str) {
    *buf = [0; U]; // null everything
    buf.iter_mut()
        .zip(new.as_bytes())
        .for_each(|(buf_char, new)| *buf_char = *new as i8);
}

/// the 1 based client index of a player entity
///
/// lives at CPlayer offset 0x58, same field the northstar launcher uses
/// (`CBasePlayer::m_nPlayerIndex`, see launcher/primedev/server/r2server.h)
pub(crate) unsafe fn player_index(player: &CPlayer) -> u32 {
    let raw = (player as *const CPlayer).cast::<u8>().add(0x58);
    let bytes = raw
        .cast::<[u8; 4]>()
        .as_ref()
        .expect("invalid player pointer");
    u32::from_le_bytes(*bytes)
}

/// reads a null terminated string out of a fixed size c_char buffer
#[inline]
pub(crate) fn get_c_char_array<const U: usize>(buf: &[c_char; U]) -> Option<String> {
    let end = buf.iter().position(|&c| c == 0)?;
    let bytes: Vec<u8> = buf[..end].iter().map(|&c| c as u8).collect();
    core::str::from_utf8(&bytes).ok().map(|s| s.to_string())
}

/// sets the clan tag of the given player
///
/// updates the player entity, the client's signon clan tag (survives
/// respawns) and then calls the engine's `cclient_setname`, which
/// re-broadcasts the player info so the new tag appears immediately
/// instead of waiting for the next round
#[rrplug::sqfunction(VM = "SERVER", ExportName = "SetPlayerTag")]
fn set_player_tag(player: Option<&mut CPlayer>, tag: String) -> Result<(), String> {
    let player = player.ok_or_else(|| "passed a non player entity".to_string())?;

    if tag.len() > MAX_TAG_LEN {
        return Err(format!(
            "tag is too long (max {} chars, got {})",
            MAX_TAG_LEN,
            tag.len()
        ));
    }

    let index = unsafe { player_index(player) };
    if index == 0 {
        return Err("player has no client index".to_string());
    }

    let client = unsafe {
        ENGINE_FUNCTIONS
            .wait()
            .client_array
            .add((index - 1) as usize)
            .as_mut()
            .ok_or("couldnt find player client")?
    };

    unsafe {
        // remember the current server name so we can restore it
        let name = get_c_char_array(&client.m_szServerName).unwrap_or_default();

        // HACK (from bp-ort): setting the player name via the engine
        // function re-sends the player info, which also carries the
        // clan tag - so the tag updates in real time
        set_c_char_array(&mut client.m_szServerName, "");
        set_c_char_array(&mut client.m_szClanTag, &tag);
        set_c_char_array(&mut player.m_communityClanTag, &tag);
        (ENGINE_FUNCTIONS.wait().cclient_setname)(
            client as *mut CClient,
            (name + "\0").as_bytes().as_ptr().cast::<c_char>(),
        );
    };

    Ok(())
}

entry!(TagPlugin);