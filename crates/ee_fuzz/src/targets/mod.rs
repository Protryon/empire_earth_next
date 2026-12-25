//! The targets, by what they read. Order: network, saved games, data text, media, the lobby's JSON.

pub mod data;
pub mod lobby;
pub mod media;
pub mod mods;
pub mod network;
pub mod orders;
pub mod players;
pub mod saves;
pub mod scenarios;

use crate::{seeds, Target};

const YAML: &[&str] = &[
    "eedata: ",
    "format: 3\n",
    "- ",
    ": ",
    "\n",
    "  ",
    "{",
    "}",
    "[",
    "]",
    "&a ",
    "*a",
    "<<: ",
    "|\n",
    ">\n",
    "\"",
    "'",
    "#",
    "null",
    "true",
    ".inf",
    ".nan",
    "0x",
    "!!str ",
    "---\n",
    "...\n",
    "\\x",
    "\\u0000",
    "\u{feff}",
    "\t",
    "id: ",
];
const CSV: &[&str] = &[",", "\n", "\r\n", "\"", "\"\"", "#rows ", "#format 3\n", "id", "0x", "-", ";", "[]", ".inf"];
const JSON: &[&str] = &[
    "{",
    "}",
    "[",
    "]",
    ":",
    ",",
    "\"",
    "null",
    "true",
    "false",
    "\\u0000",
    "\\ud800",
    "\\\"",
    "\"type\":",
    "1e999",
    "-",
    "\"a\":{",
    "[[[[[[[[",
    "\u{0}",
    "\u{7f}",
    "\u{e9}",
];
const GLTF: &[&str] = &[
    "{",
    "}",
    "[",
    "]",
    ",",
    "\"count\":",
    "\"byteLength\":",
    "\"byteOffset\":",
    "\"byteStride\":",
    "\"bufferView\":",
    "\"componentType\":5121",
    "\"componentType\":5125",
    "\"type\":\"MAT4\"",
    "\"sparse\":{",
    "\"children\":[1]",
    "\"mesh\":0",
    "\"vertexStarts\":[0,",
    "\"lod0Ranges\":[[0,",
    "\"extras\":",
    "null",
    "true",
    "1e999",
    "-1",
];

macro_rules! target {
    ($name:literal, $run:path, $seeds:path, $words:expr, $growth:expr $(, $base:expr)?) => {
        Target { name: $name, run: $run, seeds: $seeds, words: $words, growth: $growth, base: 0 $(+ $base)? }
    };
}

pub static TARGETS: &[Target] = &[
    target!("netmsg", network::netmsg, seeds::netmsg, &[], 1024),
    target!("packet_factory", network::packet_factory, seeds::netmsg, &[], 4096),
    target!("unit_lists", network::unit_lists, seeds::unit_lists, &[], 1024),
    target!("tcp_datagrams", network::tcp_datagrams, seeds::tcp_datagrams, &[], 1024),
    target!("commands", network::commands, seeds::commands, &[], 1024),
    target!("run_messages", orders::run_messages, seeds::run_messages, &[], 4096),
    target!("run_host_messages", orders::run_host_messages, seeds::run_host_messages, &[], 4096),
    target!("discovery", network::discovery, seeds::discovery, JSON, 1024),
    target!("compression", saves::compression, seeds::compression, &[], 2048),
    target!("chunk", saves::chunk, seeds::chunk, &[], 2048),
    target!("archive", saves::archive, seeds::archive, &[], 2048),
    target!("save_header", saves::header, seeds::save_header, &[], 1024),
    target!("save_file", saves::save_file, seeds::save_file, &[], 2048),
    target!("save_start", saves::start, seeds::save_start, &[], 1024),
    target!("save_roster", saves::roster, seeds::save_roster, &[], 1024),
    // (the small world is some 6 MiB)
    target!("save_player", players::save_player, seeds::save_player, &[], 4096, 32 << 20),
    target!("save_calamities", players::save_calamities, seeds::save_calamities, &[], 4096, 32 << 20),
    target!("save_scenario", scenarios::save_scenario, seeds::save_scenario, &[], 4096, 32 << 20),
    target!("save_terrain", saves::terrain, seeds::save_terrain, &[], 8192),
    target!("save_regions", saves::regions, seeds::save_regions, &[], 1024),
    target!("path_storage", saves::path_storage, seeds::path_storage, &[], 1024),
    target!("graph_storage", saves::graph_storage, seeds::graph_storage, &[], 1024),
    // a new world is some 2 MiB
    target!("save_effects", saves::effects, seeds::save_effects, &[], 4096, 16 << 20),
    target!("ai_blocks", saves::ai_blocks, seeds::ai_blocks, &[], 4096),
    target!("input_batches", saves::input_batches, seeds::input_batches, &[], 4096),
    target!("match_archive", saves::match_archive, seeds::match_archive, &[], 4096, 16 << 20),
    target!("civ_file", saves::civ_file, seeds::civ_file, YAML, 1024),
    target!("yaml", data::yaml, seeds::yaml, YAML, 4096),
    target!("csv", data::csv, seeds::csv, CSV, 4096),
    target!("numbers", data::numbers, seeds::numbers, &["0x", "-", "+", ".", "e", ".inf", ".nan", " "], 1024),
    // the 65,536 rows a text may leave out, in the widest table (dbobjects)
    target!("db_tables", data::db_tables, seeds::db_tables, CSV, 16384, 65536 * 2300),
    target!("rules", data::rules, seeds::rules, YAML, 8192),
    // 1,032 bytes of samples from one, each up to 98 in the texture and the picture (1-bit grey with a tRNS)
    target!("png", media::png, seeds::png, &[], 131072),
    // up to 2^24 samples whatever the size, as the raw rows, the planes and the pixels
    target!("jpeg", media::jpeg, seeds::jpeg, &[], 65536, 256 << 20),
    target!("gltf", media::gltf, seeds::gltf, GLTF, 65536),
    target!("glb", media::glb, seeds::glb, &[], 65536),
    target!("mod_models", mods::models, seeds::mod_models, &[], 65536),
    target!("mod_textures", mods::textures, seeds::mod_textures, &[], 4096),
    target!("lobby_json", lobby::json, seeds::lobby_json, JSON, 4096),
    target!("relay_frame", lobby::relay_frame, seeds::relay_frame, &[], 1024),
];
