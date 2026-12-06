include_directories(../BWAPIClient/Source)

add_executable(ExampleAIClient Source/ExampleAIClient.cpp)
target_link_libraries(ExampleAIClient BWAPIClient)
