
include_directories(
  ../Util/Source
  ../BWAPICore
  ../Shared
  ../include/BWAPI/Client
)

add_library(BWAPIClient STATIC
  Source/BulletImpl.cpp
  Source/Client.cpp
  Source/ForceImpl.cpp
  Source/GameImpl.cpp
  Source/PlayerImpl.cpp
  Source/RegionImpl.cpp
  Source/UnitImpl.cpp
  ../Shared/BulletShared.cpp
  ../Shared/ForceShared.cpp
  ../Shared/GameShared.cpp
  ../Shared/PlayerShared.cpp
  ../Shared/RegionShared.cpp
  ../Shared/UnitShared.cpp
)

# Not libBWAPI: the server has its own BWAPI::GameImpl, and a client needs this one.
target_link_libraries(BWAPIClient BWAPILIB rt)

set_property(TARGET BWAPIClient PROPERTY POSITION_INDEPENDENT_CODE ON)

install(TARGETS BWAPIClient
  RUNTIME DESTINATION bin
  LIBRARY DESTINATION lib
  ARCHIVE DESTINATION lib
)
