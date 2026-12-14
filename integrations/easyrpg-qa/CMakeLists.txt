cmake_minimum_required(VERSION 3.22)
project(sgd_maker_easyrpg_qa LANGUAGES CXX)

set(SGD_EASYRPG_PLAYER_COMMIT "546b1bb690e9eafc0da8bd6e987bff517703e01b")
set(SGD_EASYRPG_LIBLCF_COMMIT "eb478d9ab643fe5f4ee2009fc09cd8a4cf237287")

if(NOT DEFINED EASYRPG_PLAYER_SOURCE)
	message(FATAL_ERROR "Set EASYRPG_PLAYER_SOURCE to the pinned EasyRPG Player checkout")
endif()
if(NOT DEFINED EASYRPG_QA_JSON_INCLUDE)
	message(FATAL_ERROR "Set EASYRPG_QA_JSON_INCLUDE to the directory containing nlohmann/json.hpp")
endif()

find_package(Git REQUIRED)
foreach(checkout IN ITEMS "${EASYRPG_PLAYER_SOURCE}" "${EASYRPG_PLAYER_SOURCE}/lib/liblcf")
	if(NOT EXISTS "${checkout}/.git")
		message(FATAL_ERROR "Expected a git checkout at ${checkout}")
	endif()
	execute_process(
		COMMAND "${GIT_EXECUTABLE}" -C "${checkout}" status --porcelain --untracked-files=all
		OUTPUT_VARIABLE CHECKOUT_CHANGES OUTPUT_STRIP_TRAILING_WHITESPACE
		COMMAND_ERROR_IS_FATAL ANY
	)
	if(NOT CHECKOUT_CHANGES STREQUAL "")
		message(FATAL_ERROR "Expected a clean pinned checkout at ${checkout}: ${CHECKOUT_CHANGES}")
	endif()
endforeach()
execute_process(
	COMMAND "${GIT_EXECUTABLE}" -C "${EASYRPG_PLAYER_SOURCE}" rev-parse HEAD
	OUTPUT_VARIABLE PLAYER_ACTUAL_COMMIT OUTPUT_STRIP_TRAILING_WHITESPACE
	COMMAND_ERROR_IS_FATAL ANY
)
execute_process(
	COMMAND "${GIT_EXECUTABLE}" -C "${EASYRPG_PLAYER_SOURCE}/lib/liblcf" rev-parse HEAD
	OUTPUT_VARIABLE LIBLCF_ACTUAL_COMMIT OUTPUT_STRIP_TRAILING_WHITESPACE
	COMMAND_ERROR_IS_FATAL ANY
)
if(NOT PLAYER_ACTUAL_COMMIT STREQUAL SGD_EASYRPG_PLAYER_COMMIT)
	message(FATAL_ERROR "Expected EasyRPG Player ${SGD_EASYRPG_PLAYER_COMMIT}, got ${PLAYER_ACTUAL_COMMIT}")
endif()
if(NOT LIBLCF_ACTUAL_COMMIT STREQUAL SGD_EASYRPG_LIBLCF_COMMIT)
	message(FATAL_ERROR "Expected liblcf ${SGD_EASYRPG_LIBLCF_COMMIT}, got ${LIBLCF_ACTUAL_COMMIT}")
endif()

set(PLAYER_TARGET_PLATFORM SDL2 CACHE STRING "EasyRPG build backend" FORCE)
set(PLAYER_ENABLE_TESTS OFF CACHE BOOL "The SGD runner is the test executable" FORCE)
set(PLAYER_AUDIO_BACKEND OFF CACHE STRING "Disable audio in the headless QA helper" FORCE)
set(PLAYER_BUILD_LIBLCF ON CACHE BOOL "Build the EasyRPG-pinned liblcf" FORCE)
set(PLAYER_BUILD_EXECUTABLE OFF CACHE BOOL "Do not build the graphical Player" FORCE)

add_subdirectory("${EASYRPG_PLAYER_SOURCE}" "${CMAKE_BINARY_DIR}/easyrpg-player")

add_executable(sgd-maker-easyrpg-qa-runner
	runner.cpp
	"${EASYRPG_PLAYER_SOURCE}/tests/mock_game.cpp"
)
target_include_directories(sgd-maker-easyrpg-qa-runner PRIVATE
	"${EASYRPG_PLAYER_SOURCE}/src"
	"${EASYRPG_PLAYER_SOURCE}/tests"
	"${EASYRPG_QA_JSON_INCLUDE}"
)
target_compile_features(sgd-maker-easyrpg-qa-runner PRIVATE cxx_std_17)
target_link_libraries(sgd-maker-easyrpg-qa-runner PRIVATE EasyRPG_Player)
