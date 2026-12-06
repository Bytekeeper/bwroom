
option(USE_OPENBW "Use OpenBW" ON)

include_directories(include)

option(USE_BWROOM "Run BWAPI on the bwroom simulation instead of openbw" ON)

if (USE_BWROOM)
  include_directories(OpenBWData)
  add_subdirectory(OpenBWData/bwroom_build)
  add_library(BWData ALIAS BWData_bwroom)
elseif (USE_OPENBW)
  include_directories(OpenBWData)
  add_subdirectory(OpenBWData)
  add_library(BWData ALIAS OpenBWData)
endif()

add_subdirectory(BWAPICore)
add_subdirectory(BWAPILIB)
add_subdirectory(BWAPI)
add_subdirectory(BWAPILauncher)
add_subdirectory(BWAPIClient)

add_subdirectory(ExampleAIClient)
add_subdirectory(ExampleAIModule)

install(FILES "./include/BWAPI.h" DESTINATION include)
install(DIRECTORY "./include/BWAPI" DESTINATION include)
