/*
 * SPDX-License-Identifier: GPL-3.0-only
 *
 * This separate QA helper exercises EasyRPG Player's game state for differential
 * tests. It is not linked into SGD Maker's Rust core or MCP server.
 */
#include "game_actors.h"
#include "game_constants.h"
#include "game_party.h"
#include "game_pictures.h"
#include "game_player.h"
#include "game_screen.h"
#include "game_switches.h"
#include "game_system.h"
#include "game_variables.h"
#include "input.h"
#include "main_data.h"
#include "mock_game.h"
#include "player.h"

#include <lcf/ldb/reader.h>
#include <lcf/lmt/reader.h>
#include <lcf/lmu/reader.h>

#include <nlohmann/json.hpp>

#include <algorithm>
#include <cstdio>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <limits>
#include <stdexcept>
#include <string>

namespace {

using Json = nlohmann::json;

std::filesystem::path map_path(const std::filesystem::path& project, int map_id) {
	char name[32]{};
	std::snprintf(name, sizeof(name), "Map%04d.lmu", map_id);
	return project / name;
}

std::unique_ptr<lcf::rpg::Database> load_database(const std::filesystem::path& project) {
	std::ifstream stream(project / "RPG_RT.ldb", std::ios::binary);
	if (!stream) {
		throw std::runtime_error("cannot open RPG_RT.ldb");
	}
	auto database = lcf::LDB_Reader::Load(stream, "windows-1252");
	if (!database) {
		throw std::runtime_error("liblcf could not parse RPG_RT.ldb");
	}
	return database;
}

std::unique_ptr<lcf::rpg::TreeMap> load_treemap(const std::filesystem::path& project) {
	std::ifstream stream(project / "RPG_RT.lmt", std::ios::binary);
	if (!stream) {
		throw std::runtime_error("cannot open RPG_RT.lmt");
	}
	auto treemap = lcf::LMT_Reader::Load(stream, "windows-1252");
	if (!treemap) {
		throw std::runtime_error("liblcf could not parse RPG_RT.lmt");
	}
	return treemap;
}

std::unique_ptr<lcf::rpg::Map> load_map(
		const std::filesystem::path& project, int map_id) {
	auto path = map_path(project, map_id);
	std::ifstream stream(path, std::ios::binary);
	if (!stream) {
		throw std::runtime_error("cannot open map file: " + path.filename().string());
	}
	auto map = lcf::LMU_Reader::Load(stream, "windows-1252");
	if (!map) {
		throw std::runtime_error("liblcf could not parse " + path.filename().string());
	}
	return map;
}

int direction_from_string(const std::string& value) {
	if (value == "up") return Game_Character::Up;
	if (value == "right") return Game_Character::Right;
	if (value == "down") return Game_Character::Down;
	if (value == "left") return Game_Character::Left;
	throw std::runtime_error("direction must be up, right, down, or left");
}

int read_positive_id(const Json& value, const char* field) {
	if (!value.is_number_integer()) {
		throw std::runtime_error(std::string(field) + " must be an integer");
	}
	const auto id = value.get<long long>();
	if (id <= 0 || id > std::numeric_limits<int>::max()) {
		throw std::runtime_error(std::string(field) + " must be a positive 32-bit integer");
	}
	return static_cast<int>(id);
}

void configure_runtime(const Json& request) {
	Main_Data::game_switches->SetWarning(0);
	Main_Data::game_variables->SetWarning(0);
	const auto& switches = request.value("switches", Json::object());
	for (auto it = switches.begin(); it != switches.end(); ++it) {
		std::size_t parsed = 0;
		int id = 0;
		try {
			id = std::stoi(it.key(), &parsed);
		} catch (const std::exception&) {
			throw std::runtime_error("switch IDs must be positive integers");
		}
		if (parsed != it.key().size() || id <= 0 || !it.value().is_boolean()) {
			throw std::runtime_error("switch entries must use positive IDs and boolean values");
		}
		Main_Data::game_switches->Set(id, it.value().get<bool>());
	}

	const auto& variables = request.value("variables", Json::object());
	for (auto it = variables.begin(); it != variables.end(); ++it) {
		std::size_t parsed = 0;
		int id = 0;
		try {
			id = std::stoi(it.key(), &parsed);
		} catch (const std::exception&) {
			throw std::runtime_error("variable IDs must be positive integers");
		}
		if (parsed != it.key().size() || id <= 0 || !it.value().is_number_integer()) {
			throw std::runtime_error("variable entries must use positive IDs and integer values");
		}
		Main_Data::game_variables->Set(id, it.value().get<int>());
	}

	const auto configure_party_presence = [&request](const char* field, bool actors) {
		const auto& states = request.value(field, Json::object());
		if (!states.is_object()) {
			throw std::runtime_error(std::string(field) + " must be an object of positive IDs and booleans");
		}
		for (auto it = states.begin(); it != states.end(); ++it) {
			std::size_t parsed = 0;
			int id = 0;
			try {
				id = std::stoi(it.key(), &parsed);
			} catch (const std::exception&) {
				throw std::runtime_error(std::string(field) + " IDs must be positive integers");
			}
			if (parsed != it.key().size() || id <= 0 || !it.value().is_boolean()) {
				throw std::runtime_error(std::string(field) + " entries must use positive IDs and boolean values");
			}
			if (actors) {
				if (!Main_Data::game_actors->ActorExists(id)) {
					throw std::runtime_error(std::string(field) + " references an actor absent from the database");
				}
				if (it.value().get<bool>()) Main_Data::game_party->AddActor(id);
			} else {
				if (id > static_cast<int>(lcf::Data::items.size())) {
					throw std::runtime_error("items references an item absent from the database");
				}
				if (it.value().get<bool>()) Main_Data::game_party->AddItem(id, 1);
			}
		}
	};
	configure_party_presence("items", false);
	configure_party_presence("actors", true);
}

void reset_runtime_state() {
	Main_Data::game_switches = std::make_unique<Game_Switches>();
	Main_Data::game_variables = std::make_unique<Game_Variables>(Game_Variables::min_2k3, Game_Variables::max_2k3);
	Main_Data::game_party = std::make_unique<Game_Party>();
}

void validate_page_runtime_state(const lcf::rpg::Event& event, const Json& state) {
	const auto require_id = [&state](bool enabled, const char* field, int id) {
		if (!enabled) return;
		if (id <= 0) {
			throw std::runtime_error(std::string("event page has an invalid ") + field + " condition ID");
		}
		const auto values = state.value(field, Json::object());
		if (!values.is_object() || !values.contains(std::to_string(id))) {
			throw std::runtime_error(std::string("event_page state must explicitly include ") + field + " ID " + std::to_string(id));
		}
	};
	for (const auto& page : event.pages) {
		const auto& condition = page.condition;
		require_id(condition.flags.switch_a, "switches", condition.switch_a_id);
		require_id(condition.flags.switch_b, "switches", condition.switch_b_id);
		require_id(condition.flags.variable, "variables", condition.variable_id);
		require_id(condition.flags.item, "items", condition.item_id);
		require_id(condition.flags.actor, "actors", condition.actor_id);
		if (condition.flags.timer || condition.flags.timer2) {
			throw std::runtime_error("event_page queries do not model timer conditions");
		}
	}
}

Json run_case(const Json& request) {
	if (!request.is_object()) {
		throw std::runtime_error("request must be a JSON object");
	}
	if (request.value("schema_version", 0) != 1) {
		throw std::runtime_error("unsupported request schema_version");
	}
	if (!request.contains("case_id") || !request.at("case_id").is_string() ||
			request.at("case_id").get<std::string>().empty()) {
		throw std::runtime_error("case_id must be a non-empty string");
	}
	const auto project = std::filesystem::canonical(request.at("project").get<std::string>());
	if (!std::filesystem::is_directory(project)) {
		throw std::runtime_error("project must be a directory");
	}
	const int map_id = read_positive_id(request.at("map_id"), "map_id");
	const auto operation = request.value("operation", std::string("move"));
	if (operation != "move" && operation != "event_page") {
		throw std::runtime_error("operation must be move or event_page");
	}
	int from_x = 0;
	int from_y = 0;
	int direction = Game_Character::Down;
	int event_id = 0;
	if (operation == "move") {
		const auto from = request.at("from");
		from_x = from.at("x").get<int>();
		from_y = from.at("y").get<int>();
		direction = direction_from_string(request.at("direction").get<std::string>());
	} else {
		event_id = read_positive_id(request.at("event_id"), "event_id");
		const auto& states = request.at("states");
		if (!states.is_array() || states.empty() || states.size() > 16) {
			throw std::runtime_error("event_page states must contain 1 to 16 explicit runtime states");
		}
		for (const auto& state : states) {
			if (!state.is_object()) {
				throw std::runtime_error("each event_page state must be an object");
			}
		}
	}

	Player::encoding = "windows-1252";
	Player::game_config.engine = Player::EngineRpg2k3 | Player::EngineMajorUpdated | Player::EngineEnglish;
	Player::screen_width = 20;
	Player::screen_height = 15;

	// MockGame supplies the same global game-state scaffolding used by Player tests.
	const MockGame mock(MockMap::eNone);
	auto database = load_database(project);
	auto treemap = load_treemap(project);
	auto map = load_map(project, map_id);
	if (operation == "event_page") {
		const auto event = std::find_if(map->events.begin(), map->events.end(), [event_id](const lcf::rpg::Event& item) {
			return item.ID == event_id;
		});
		if (event == map->events.end()) {
			throw std::runtime_error("event_id is absent from the selected map");
		}
		for (const auto& state : request.at("states")) {
			validate_page_runtime_state(*event, state);
		}
	}
	if (from_x < 0 || from_y < 0 || from_x >= map->width || from_y >= map->height) {
		throw std::runtime_error("origin coordinates are outside the map");
	}
	lcf::Data::data = std::move(*database);
	lcf::Data::treemap = std::move(*treemap);
	Main_Data::game_actors = std::make_unique<Game_Actors>();
	Main_Data::game_actors->ReloadActors();
	Main_Data::game_player->SetMapId(map_id);
	if (operation == "move") {
		configure_runtime(request);
	} else {
		configure_runtime(Json::object());
	}
	Game_Map::Setup(std::move(map));
	Game_Map::Refresh();
	if (operation == "event_page") {
		Json observations = Json::array();
		for (const auto& state : request.at("states")) {
			reset_runtime_state();
			configure_runtime(state);
			Game_Map::Refresh();
			auto* event = Game_Map::GetEvent(event_id);
			if (event == nullptr) {
				throw std::runtime_error("event_id is absent from the selected map");
			}
			const auto* page = event->GetActivePage();
			observations.push_back({
				{"runtime_state", {
					{"switches", state.value("switches", Json::object())},
					{"variables", state.value("variables", Json::object())},
					{"items", state.value("items", Json::object())},
					{"actors", state.value("actors", Json::object())},
				}},
				{"active_page_id", page == nullptr ? Json(nullptr) : Json(page->ID)},
			});
		}
		return Json{
			{"schema_version", 1},
			{"engine", "EasyRPG Player"},
			{"engine_commit", "546b1bb690e9eafc0da8bd6e987bff517703e01b"},
			{"case_id", request.at("case_id")},
			{"map_id", map_id},
			{"event_id", event_id},
			{"observations", observations},
		};
	}

	auto& player = *Main_Data::game_player;
	player.SetX(from_x);
	player.SetY(from_y);
	Input::ResetKeys();
	const bool accepted = player.Move(direction);

	const int to_x = player.GetX();
	const int to_y = player.GetY();
	const bool moved = to_x != from_x || to_y != from_y;
	return Json{
		{"schema_version", 1},
		{"engine", "EasyRPG Player"},
		{"engine_commit", "546b1bb690e9eafc0da8bd6e987bff517703e01b"},
		{"case_id", request.at("case_id")},
		{"map_id", map_id},
		{"from", {{"x", from_x}, {"y", from_y}}},
		{"direction", request.at("direction")},
		{"runtime_state", {
			{"switches", request.value("switches", Json::object())},
			{"variables", request.value("variables", Json::object())},
			{"items", request.value("items", Json::object())},
			{"actors", request.value("actors", Json::object())},
		}},
		{"to", {{"x", to_x}, {"y", to_y}}},
		{"moved", moved},
		{"move_accepted", accepted},
		{"status", moved ? "PASSABLE" : "BLOCKED"},
	};
}

} // namespace

int main() {
	try {
		Json request;
		std::string line;
		if (!std::getline(std::cin, line) || line.size() > 1024 * 1024) {
			throw std::runtime_error("request must be one JSON line of at most 1 MiB");
		}
		request = Json::parse(line);
		std::cout << run_case(request).dump() << '\n';
		return 0;
	} catch (const std::exception& error) {
		std::cerr << error.what() << '\n';
		return 2;
	}
}
