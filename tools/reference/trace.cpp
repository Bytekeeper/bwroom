// Writes one line per game frame: "<frame> <random state> <state hash>".
// Internal details (list order, sprite numbers, script addresses, paths) stay out of the hash,
// because only the game state has to match. The Rust side must hash the same values in the same order.
//
// usage: trace <data-dir> <replay> <out-file> [<dump-frame> <dump-file>]
#include <iostream> // bwgame.h uses std::cout without including this
#include <algorithm>
#include <array>
#include <cstdint>
#include <cstdio>
#include <fstream>
#include <limits>
#include <vector>
#include "bwgame.h"
#include "replay.h"

using namespace bwgame;

static_assert((int)UnitTypes::None == 228 && (int)UpgradeTypes::None == 61 && (int)TechTypes::None == 44, "table sizes in write_players are wrong");

struct sink_t {
	uint64_t hash = 1469598103934665603ull;
	FILE* dump = nullptr;
	void mix(uint64_t v) { hash = (hash ^ v) * 1099511628211ull; }
	void rec(const char* name, int64_t id = -1) {
		mix(id);
		if (dump) fprintf(dump, "\n%s %lld:", name, (long long)id);
	}
	void f(const char* name, int64_t v) {
		mix(v);
		if (dump) fprintf(dump, " %s=%lld", name, (long long)v);
	}
};

template<typename T> int64_t type_of(const T* p) { return p ? (int64_t)p->id : -1; }
int64_t unit_ref(const unit_t* u) { return u ? (int64_t)u->index : -1; }

void write_players(sink_t& s, const state& st) {
	for (int p = 0; p != 12; ++p) {
		s.rec("player", p);
		s.f("controller", st.players[p].controller);
		s.f("race", (int)st.players[p].race);
		s.f("force", st.players[p].force);
		s.f("victory", st.players[p].victory_state);
		s.f("minerals", st.current_minerals[p]);
		s.f("gas", st.current_gas[p]);
		s.f("minerals_total", st.total_minerals_gathered[p]);
		s.f("gas_total", st.total_gas_gathered[p]);
		// Scores are left out: openbw gets them wrong when a Zerg building is cancelled.
		s.f("vision", st.shared_vision[p]);
		for (int race = 0; race != 3; ++race) {
			s.f("supply_used", st.supply_used[p][race].raw_value);
			s.f("supply_max", st.supply_available[p][race].raw_value);
		}
		for (int other = 0; other != 12; ++other) s.f("ally", st.alliances[p][other]);
		for (int i = 0; i != 61; ++i) s.f("upgrade", st.upgrade_levels[p][(UpgradeTypes)i]);
		for (int i = 0; i != 44; ++i) s.f("tech", st.tech_researched[p][(TechTypes)i]);
		for (int i = 0; i != 228; ++i) s.f("count", st.unit_counts[p][(UnitTypes)i]);
		for (int i = 0; i != 228; ++i) s.f("done", st.completed_unit_counts[p][(UnitTypes)i]);
		for (int i = 0; i != 61; ++i) s.f("upgrading", st.upgrade_upgrading[p][(UpgradeTypes)i]);
		for (int i = 0; i != 44; ++i) s.f("researching", st.tech_researching[p][(TechTypes)i]);
		s.f("factories", st.factory_counts[p]);
		s.f("buildings", st.building_counts[p]);
		s.f("non_buildings", st.non_building_counts[p]);
		s.f("factories_done", st.completed_factory_counts[p]);
		s.f("buildings_done", st.completed_building_counts[p]);
		s.f("non_buildings_done", st.completed_non_building_counts[p]);
		s.f("buildings_ever", st.total_buildings_ever_completed[p]);
		s.f("non_buildings_ever", st.total_non_buildings_ever_completed[p]);
		s.f("trigger_wait", st.trigger_wait_timers[p]);
		s.f("trigger_waiting", st.trigger_waiting[p]);
	}
}

void write_unit(sink_t& s, const state_functions& funcs, const unit_t* u, int list) {
	s.rec("unit", u->index);
	s.f("list", list);
	s.f("generation", u->unit_id_generation);
	s.f("type", type_of(u->unit_type));
	s.f("prev_type", type_of(u->previous_unit_type));
	s.f("owner", u->owner);
	s.f("status", (uint32_t)u->status_flags);
	s.f("x", u->position.x);
	s.f("y", u->position.y);
	s.f("exact_x", u->exact_position.x.raw_value);
	s.f("exact_y", u->exact_position.y.raw_value);
	s.f("hp", u->hp.raw_value);
	s.f("shield", u->shield_points.raw_value);
	s.f("energy", u->energy.raw_value);
	s.f("heading", (int)u->heading.raw_value);
	s.f("speed", u->current_speed.raw_value);
	s.f("vel_x", u->velocity.x.raw_value);
	s.f("vel_y", u->velocity.y.raw_value);
	s.f("move_x", u->move_target.pos.x);
	s.f("move_y", u->move_target.pos.y);
	s.f("move_unit", unit_ref(u->move_target.unit));
	s.f("movement_flags", u->movement_flags);
	s.f("movement_state", u->movement_state);
	s.f("order", type_of(u->order_type));
	s.f("order_state", u->order_state);
	s.f("order_timer", u->main_order_timer);
	s.f("order_x", u->order_target.pos.x);
	s.f("order_y", u->order_target.pos.y);
	s.f("order_unit", unit_ref(u->order_target.unit));
	s.f("order2", type_of(u->secondary_order_type));
	s.f("order2_state", u->secondary_order_state);
	s.f("ground_cd", u->ground_weapon_cooldown);
	s.f("air_cd", u->air_weapon_cooldown);
	s.f("spell_cd", u->spell_cooldown);
	s.f("auto_target", unit_ref(u->auto_target_unit));
	s.f("connected", unit_ref(u->connected_unit));
	s.f("subunit", unit_ref(u->subunit));
	// The kill count is left out: openbw never counts kills.
	s.f("carrying", u->carrying_flags);
	s.f("build_time", u->remaining_build_time);
	for (const unit_type_t* t : u->build_queue) s.f("queue", type_of(t));
	for (const order_t* o : ptr(u->order_queue)) {
		s.f("q_order", type_of(o->order_type));
		s.f("q_x", o->target.position.x);
		s.f("q_y", o->target.position.y);
		s.f("q_unit", unit_ref(o->target.unit));
	}
	s.f("remove_timer", u->remove_timer);
	s.f("matrix_hp", u->defensive_matrix_hp.raw_value);
	s.f("matrix_timer", u->defensive_matrix_timer);
	s.f("stim", u->stim_timer);
	s.f("ensnare", u->ensnare_timer);
	s.f("lockdown", u->lockdown_timer);
	s.f("irradiate", u->irradiate_timer);
	s.f("stasis", u->stasis_timer);
	s.f("plague", u->plague_timer);
	s.f("storm", u->storm_timer);
	s.f("parasite", u->parasite_flags);
	s.f("blinded", u->blinded_by);
	s.f("maelstrom", u->maelstrom_timer);
	s.f("acid", u->acid_spore_count);
	s.f("order_unit_type", type_of(u->order_unit_type));
	s.f("order_queue_count", (int64_t)u->order_queue_count);
	s.f("order_process_timer", (int64_t)u->order_process_timer);
	s.f("order2_timer", (int64_t)u->secondary_order_timer);
	s.f("cloak_counter", (int64_t)u->cloak_counter);
	s.f("detected_flags", (uint32_t)u->detected_flags);
	s.f("damage_overlay_state", (int64_t)u->damage_overlay_state);
	s.f("hp_rate", u->hp_construction_rate.raw_value);
	s.f("shield_rate", u->shield_construction_rate.raw_value);
	s.f("previous_hp", (int64_t)u->previous_hp);
	s.f("rank_increase", (int64_t)u->rank_increase);
	s.f("last_attacking_player", (int64_t)u->last_attacking_player);
	s.f("user_action_flags", (int64_t)u->user_action_flags);
	s.f("wireframe_randomizer", (int64_t)u->wireframe_randomizer);
	s.f("move_target_timer", (int64_t)u->move_target_timer);
	s.f("current_build_unit", unit_ref(u->current_build_unit));
	s.f("pathing_flags", (int64_t)u->pathing_flags);
	s.f("pathing_collision_counter", (int64_t)u->pathing_collision_counter);
	s.f("is_being_healed", (int64_t)u->is_being_healed);
	s.f("irradiated_by", unit_ref(u->irradiated_by));
	s.f("irradiate_owner", (int64_t)u->irradiate_owner);
	s.f("next_hit", (int64_t)u->next_hit_near_target_position_index);
	s.f("air_strength", (int64_t)u->air_strength);
	s.f("ground_strength", (int64_t)u->ground_strength);
	s.f("repulse_flags", (int64_t)u->repulse_flags);
	s.f("repulse_index", (int64_t)u->repulse_index);
	s.f("turn_rate", u->flingy_turn_rate.raw_value);
	s.f("top_speed", u->flingy_top_speed.raw_value);
	s.f("next_speed", u->next_speed.raw_value);
	s.f("accel", u->flingy_acceleration.raw_value);
	s.f("movement_type", (int64_t)u->flingy_movement_type);
	s.f("order_signal", (int64_t)u->order_signal);
	s.f("wp_x", (int64_t)u->next_movement_waypoint.x);
	s.f("wp_y", (int64_t)u->next_movement_waypoint.y);
	s.f("twp_x", (int64_t)u->next_target_waypoint.x);
	s.f("twp_y", (int64_t)u->next_target_waypoint.y);
	s.f("heading_d", (int)u->desired_velocity_direction.raw_value);
	s.f("heading_c", (int)u->current_velocity_direction.raw_value);
	s.f("heading_n", (int)u->next_velocity_direction.raw_value);
	s.f("repulse_dir", (int)u->repulse_direction.raw_value);
	for (int t : u->acid_spore_time) s.f("acid_time", t);
	for (auto& r : u->loaded_units) s.f("loaded", r.raw_value);
	if (funcs.ut_worker(u)) {
		s.f("w_powerup", unit_ref(u->worker.powerup));
		s.f("w_res_x", u->worker.target_resource_position.x);
		s.f("w_res_y", u->worker.target_resource_position.y);
		s.f("w_res", unit_ref(u->worker.target_resource_unit));
		s.f("w_repair", u->worker.repair_timer);
		s.f("w_gathering", u->worker.is_gathering);
		s.f("w_carried", u->worker.resources_carried);
		s.f("w_target", unit_ref(u->worker.gather_target));
	}
	if (funcs.ut_building(u)) {
		s.f("b_addon", unit_ref(u->building.addon));
		s.f("b_addon_type", type_of(u->building.addon_build_type));
		s.f("b_time", u->building.upgrade_research_time);
		s.f("b_tech", type_of(u->building.researching_type));
		s.f("b_upgrade", type_of(u->building.upgrading_type));
		s.f("b_larva", u->building.larva_timer);
		s.f("b_landing", u->building.is_landing);
		s.f("b_creep", u->building.creep_timer);
		s.f("b_level", u->building.upgrading_level);
		s.f("b_rally_x", u->building.rally.pos.x);
		s.f("b_rally_y", u->building.rally.pos.y);
		s.f("b_rally", unit_ref(u->building.rally.unit));
	}
	if (funcs.ut_resource(u)) {
		s.f("r_count", u->building.resource.resource_count);
		s.f("r_iscript", u->building.resource.resource_iscript);
		s.f("r_gathered", u->building.resource.is_being_gathered);
		for (const unit_t* n : ptr(u->building.resource.gather_queue)) s.f("r_queue", n->index);
	}
	if (funcs.unit_is(u, UnitTypes::Terran_Nuclear_Silo)) {
		s.f("silo_nuke", unit_ref(u->building.silo.nuke));
		s.f("silo_ready", u->building.silo.ready);
	}
	if (funcs.unit_is_hatchery(u)) for (int v : u->building.hatchery.larva_spawn_side_values) s.f("larva_side", v);
	if (funcs.unit_is_nydus(u)) s.f("nydus", unit_ref(u->building.nydus.exit));
	if (funcs.unit_is_vulture(u)) s.f("mines", u->vulture.spider_mine_count);
	if (funcs.unit_is_carrier(u) || funcs.unit_is_reaver(u)) {
		s.f("c_inside", u->carrier.inside_count);
		s.f("c_outside", u->carrier.outside_count);
		for (const unit_t* n : ptr(u->carrier.inside_units)) s.f("c_in", n->index);
		for (const unit_t* n : ptr(u->carrier.outside_units)) s.f("c_out", n->index);
	}
	if (funcs.unit_is_fighter(u)) {
		s.f("f_parent", unit_ref(u->fighter.parent));
		s.f("f_outside", u->fighter.is_outside);
	}
}

std::vector<int64_t> sprite_values(const sprite_t* sp) {
	std::vector<int64_t> v{type_of(sp->sprite_type), sp->owner, sp->position.x, sp->position.y,
		sp->elevation_level, sp->visibility_flags, sp->flags};
	for (const image_t* im : ptr(sp->images)) {
		v.insert(v.end(), {type_of(im->image_type), im->modifier, im->flags, im->offset.x, im->offset.y,
			(int64_t)im->frame_index, im->iscript_state.animation, im->iscript_state.wait});
	}
	return v;
}

std::vector<int64_t> bullet_values(const bullet_t* b) {
	return {type_of(b->weapon_type), b->owner, b->bullet_state, b->position.x, b->position.y,
		b->exact_position.x.raw_value, b->exact_position.y.raw_value, b->hp.raw_value,
		(int64_t)b->heading.raw_value, b->current_speed.raw_value, b->remaining_time, b->hit_flags,
		b->remaining_bounces, unit_ref(b->bullet_target),
		unit_ref(b->bullet_owner_unit), unit_ref(b->prev_bounce_unit), (int64_t)b->hit_near_target_position_index,
		b->next_movement_waypoint.x, b->next_movement_waypoint.y, b->next_speed.raw_value, b->velocity.x.raw_value, b->velocity.y.raw_value};
}

// Sprites and bullets have no number that the game state depends on, so they compare as sorted sets.
void write_sorted(sink_t& s, const char* name, std::vector<std::vector<int64_t>>& rows) {
	std::sort(rows.begin(), rows.end());
	s.rec(name, rows.size());
	for (auto& row : rows) {
		if (s.dump) fprintf(s.dump, "\n ");
		for (int64_t v : row) s.f("v", v);
	}
}

void write_state(sink_t& s, const state_functions& funcs, const state& st) {
	s.rec("game");
	s.f("frame", st.current_frame);
	s.f("random", st.lcg_rand_state);
	s.f("random_calls", st.total_random_counts);
	s.f("order_timer", st.order_timer_counter);
	s.f("order2_timer", st.secondary_order_timer_counter);
	s.f("tiles_countdown", st.update_tiles_countdown);
	s.f("trigger_timer", st.trigger_timer);
	s.f("webbed", st.disruption_webbed_units);
	s.f("last_error", st.last_error);
	s.f("psi_update", st.update_psionic_matrix);
	s.f("bullet_clockwise", st.prev_bullet_heading_offset_clockwise);
	s.f("lurker_index", st.recent_lurker_hit_current_index);
	s.f("creep_recede", st.creep_life.recede_timer);
	s.f("creep_dead", st.creep_life.check_dead_unit_timer);
	for (size_t i = 0; i != st.creep_life.lists_size.size(); ++i) s.f("creep_list", st.creep_life.lists_size[i]);
	s.f("creep_free", st.creep_life.free_list_size);
	for (uint8_t v : st.repulse_field) s.mix(v);
	write_players(s, st);

	std::vector<std::pair<const unit_t*, int>> units;
	for (const unit_t* u : ptr(st.visible_units)) units.push_back({u, 0});
	for (const unit_t* u : ptr(st.hidden_units)) units.push_back({u, 1});
	for (const unit_t* u : ptr(st.map_revealer_units)) units.push_back({u, 2});
	std::sort(units.begin(), units.end(), [](auto& a, auto& b) { return a.first->index < b.first->index; });
	s.rec("units", units.size());
	for (auto& e : units) write_unit(s, funcs, e.first, e.second);

	std::vector<std::vector<int64_t>> rows;
	for (const bullet_t* b : ptr(st.active_bullets)) rows.push_back(bullet_values(b));
	write_sorted(s, "bullets", rows);

	rows.clear();
	for (auto& line : st.sprites_on_tile_line) {
		for (const sprite_t* sp : ptr(line)) rows.push_back(sprite_values(sp));
	}
	write_sorted(s, "sprites", rows);

	s.rec("tiles", st.tiles.size());
	for (size_t i = 0; i != st.tiles.size(); ++i) {
		const tile_t& t = st.tiles[i];
		s.mix((uint64_t)t.visible | (uint64_t)t.explored << 8 | (uint64_t)t.flags << 16 | (uint64_t)st.tiles_mega_tile_index[i] << 32);
	}
}

int main(int argc, char** argv) {
	if (argc != 4 && argc != 6) {
		fprintf(stderr, "usage: trace <data-dir> <replay> <out-file> [<dump-frame> <dump-file>]\n");
		return 2;
	}
	std::cout.setstate(std::ios::failbit); // openbw prints a debug line for every sound
	try {
		a_string dir = argv[1];
		dir += '/';
		a_string patch = std::ifstream((dir + "Patch_rt.mpq").c_str()).good() ? "Patch_rt.mpq" : "patch_rt.mpq";
		data_loading::data_files_loader<> files;
		files.add_mpq_file(dir + patch);
		files.add_mpq_file(dir + "BrooDat.mpq");
		files.add_mpq_file(dir + "StarDat.mpq");

		game_player gp;
		gp.init(files);
		replay_player rp(gp);
		rp.load_replay_file(argv[2]);
		state& st = rp.st();

		FILE* out = fopen(argv[3], "w");
		if (!out) {
			fprintf(stderr, "cannot write %s\n", argv[3]);
			return 1;
		}
		int dump_frame = argc == 6 ? atoi(argv[4]) : -1;
		for (;;) {
			sink_t s;
			if (st.current_frame == dump_frame) s.dump = fopen(argv[5], "w");
			write_state(s, rp.funcs(), st);
			if (s.dump) fclose(s.dump);
			fprintf(out, "%d %u %016llx\n", st.current_frame, st.lcg_rand_state, (unsigned long long)s.hash);
			fflush(out); // a crash later must not lose the frames already compared
			if (rp.is_done()) break;
			rp.next_frame();
		}
		fclose(out);
	} catch (const std::exception& e) {
		fprintf(stderr, "error: %s\n", e.what());
		return 1;
	}
	return 0;
}
