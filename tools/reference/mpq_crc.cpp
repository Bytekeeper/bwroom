// Prints "<name> <size> <crc32>" for each file named in <list-file>, as read by openbw's MPQ reader.
// usage: mpq_crc <mpq> <list-file>
#include <iostream>
#include <algorithm>
#include <array>
#include <cstdint>
#include <cstdio>
#include <fstream>
#include <limits>
#include <string>
#include "bwgame.h"
#include "replay.h"
using namespace bwgame;

int main(int argc, char** argv) {
	std::cout.setstate(std::ios::failbit);
	data_loading::mpq_file<> mpq{a_string(argv[1])};
	std::ifstream list(argv[2]);
	std::string name;
	data_loading::crc32_t crc;
	while (std::getline(list, name)) {
		try {
			if (!mpq.mpq.file_exists(name.c_str())) {
				printf("%s missing\n", name.c_str());
				continue;
			}
			a_vector<uint8_t> data;
			mpq(data, name.c_str());
			printf("%s %zu %08x\n", name.c_str(), data.size(), crc(data.data(), data.size()));
		} catch (const std::exception&) {
			printf("%s error\n", name.c_str());
		}
	}
}
