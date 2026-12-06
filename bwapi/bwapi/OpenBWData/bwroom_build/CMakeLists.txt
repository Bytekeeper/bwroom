# BWData on the Rust simulation.
get_filename_component(BWROOM_DIR "${CMAKE_CURRENT_SOURCE_DIR}/../../../.." ABSOLUTE)
set(BW_CAPI_LIB "${BWROOM_DIR}/target/release/libbw_capi.a")
# Always runs, because only cargo knows whether the Rust code changed.
add_custom_target(bw_capi
  COMMAND cargo build --release -p bw-capi
  WORKING_DIRECTORY "${BWROOM_DIR}"
  BYPRODUCTS "${BW_CAPI_LIB}"
)

add_library(BWData_bwroom SHARED ../BW/BWData_bwroom.cpp)
target_include_directories(BWData_bwroom PRIVATE
  ../../Util/Source
  ../../BWAPI/Source
  ..
  ${BWROOM_DIR}/crates/bw-capi
)
add_dependencies(BWData_bwroom bw_capi)
target_link_libraries(BWData_bwroom ${BW_CAPI_LIB} pthread dl m)
install(TARGETS BWData_bwroom LIBRARY DESTINATION lib)
