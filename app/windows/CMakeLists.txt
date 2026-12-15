# Project-level configuration.
cmake_minimum_required(VERSION 3.14)
project(air LANGUAGES CXX)

# The name of the executable created for the application. Change this to change
# the on-disk name of your application.
set(BINARY_NAME "air")

# Explicitly opt in to modern CMake behaviors to avoid warnings with recent
# versions of CMake.
cmake_policy(VERSION 3.14...3.25)

# Define build configuration option.
get_property(IS_MULTICONFIG GLOBAL PROPERTY GENERATOR_IS_MULTI_CONFIG)

if(IS_MULTICONFIG)
  set(CMAKE_CONFIGURATION_TYPES "Debug;Profile;Release"
    CACHE STRING "" FORCE)
else()
  if(NOT CMAKE_BUILD_TYPE AND NOT CMAKE_CONFIGURATION_TYPES)
    set(CMAKE_BUILD_TYPE "Debug" CACHE
      STRING "Flutter build mode" FORCE)
    set_property(CACHE CMAKE_BUILD_TYPE PROPERTY STRINGS
      "Debug" "Profile" "Release")
  endif()
endif()

# Define settings for the Profile build mode.
set(CMAKE_EXE_LINKER_FLAGS_PROFILE "${CMAKE_EXE_LINKER_FLAGS_RELEASE}")
set(CMAKE_SHARED_LINKER_FLAGS_PROFILE "${CMAKE_SHARED_LINKER_FLAGS_RELEASE}")
set(CMAKE_C_FLAGS_PROFILE "${CMAKE_C_FLAGS_RELEASE}")
set(CMAKE_CXX_FLAGS_PROFILE "${CMAKE_CXX_FLAGS_RELEASE}")

# Use Unicode for all projects.
add_definitions(-DUNICODE -D_UNICODE)

# Compilation settings that should be applied to most targets.
#
# Be cautious about adding new options here, as plugins use this function by
# default. In most cases, you should add new options to specific targets instead
# of modifying this function.
function(APPLY_STANDARD_SETTINGS TARGET)
  target_compile_features(${TARGET} PUBLIC cxx_std_17)
  target_compile_options(${TARGET} PRIVATE /W4 /WX /wd"4100")
  target_compile_options(${TARGET} PRIVATE /EHsc)
  target_compile_definitions(${TARGET} PRIVATE "_HAS_EXCEPTIONS=0")
  target_compile_definitions(${TARGET} PRIVATE "$<$<CONFIG:Debug>:_DEBUG>")
endfunction()

# Flutter library and tool build rules.
set(FLUTTER_MANAGED_DIR "${CMAKE_CURRENT_SOURCE_DIR}/flutter")
add_subdirectory(${FLUTTER_MANAGED_DIR})

if(DEFINED FLUTTER_APP_FLAVOR)
  set(APP_FLAVOR "${FLUTTER_APP_FLAVOR}")
else()
  set(APP_FLAVOR "staging")
endif()

# The AppUserModelID of this application, per flavor.
if(APP_FLAVOR STREQUAL "production")
  set(APPLICATION_ID "ms.air.Air")
elseif(APP_FLAVOR STREQUAL "staging")
  set(APPLICATION_ID "ms.air.Air.Staging")
else()
  set(APPLICATION_ID "ms.air.Air.${APP_FLAVOR}")
endif()

# Application build; see runner/CMakeLists.txt.
add_subdirectory("runner")

# Generated plugin build rules, which manage building the plugins and adding
# them to the application.
include(flutter/generated_plugins.cmake)

# === Installation ===
# Support files are copied into place next to the executable, so that it can
# run in place. This is done instead of making a separate bundle (as on Linux)
# so that building and running from within Visual Studio will work.
set(BUILD_BUNDLE_DIR "$<TARGET_FILE_DIR:${BINARY_NAME}>")

# Make the "install" step default, as it's required to run.
set(CMAKE_VS_INCLUDE_INSTALL_TO_DEFAULT_BUILD 1)

if(CMAKE_INSTALL_PREFIX_INITIALIZED_TO_DEFAULT)
  set(CMAKE_INSTALL_PREFIX "${BUILD_BUNDLE_DIR}" CACHE PATH "..." FORCE)
endif()

set(INSTALL_BUNDLE_DATA_DIR "${CMAKE_INSTALL_PREFIX}/data")
set(INSTALL_BUNDLE_LIB_DIR "${CMAKE_INSTALL_PREFIX}")

install(TARGETS ${BINARY_NAME} RUNTIME DESTINATION "${CMAKE_INSTALL_PREFIX}"
  COMPONENT Runtime)

install(FILES "${FLUTTER_ICU_DATA_FILE}" DESTINATION "${INSTALL_BUNDLE_DATA_DIR}"
  COMPONENT Runtime)

install(FILES "${FLUTTER_LIBRARY}" DESTINATION "${INSTALL_BUNDLE_LIB_DIR}"
  COMPONENT Runtime)

# Direct downloads update themselves through WinSparkle. This is conditional on
# the presence of the AIR_APPCAST_URL environment variable.
set(AIR_APPCAST_URL "$ENV{AIR_APPCAST_URL}")
if(AIR_APPCAST_URL)
  set(AIR_WINSPARKLE_PUBLIC_KEY "$ENV{AIR_WINSPARKLE_PUBLIC_KEY}")
  if(NOT AIR_WINSPARKLE_PUBLIC_KEY)
    message(FATAL_ERROR
      "AIR_APPCAST_URL is set, but AIR_WINSPARKLE_PUBLIC_KEY is empty")
  endif()

  set(WINSPARKLE_VERSION "0.9.4")
  set(WINSPARKLE_ARCHIVE "${CMAKE_BINARY_DIR}/WinSparkle-${WINSPARKLE_VERSION}.zip")
  file(DOWNLOAD
    "https://github.com/vslavik/winsparkle/releases/download/v${WINSPARKLE_VERSION}/WinSparkle-${WINSPARKLE_VERSION}.zip"
    "${WINSPARKLE_ARCHIVE}"
    EXPECTED_HASH SHA256=6037df37fc263bd1650a1c4949681a9d40ffe991d01f35892a406cb5d103c976
    TLS_VERIFY ON)
  file(ARCHIVE_EXTRACT INPUT "${WINSPARKLE_ARCHIVE}"
    DESTINATION "${CMAKE_BINARY_DIR}/winsparkle")
  set(WINSPARKLE_DIR "${CMAKE_BINARY_DIR}/winsparkle/WinSparkle-${WINSPARKLE_VERSION}")
  if(CMAKE_GENERATOR_PLATFORM STREQUAL "ARM64")
    set(WINSPARKLE_LIB_DIR "${WINSPARKLE_DIR}/ARM64/Release")
  else()
    set(WINSPARKLE_LIB_DIR "${WINSPARKLE_DIR}/x64/Release")
  endif()

  target_sources(${BINARY_NAME} PRIVATE "runner/updater.cpp")
  target_include_directories(${BINARY_NAME} SYSTEM PRIVATE "${WINSPARKLE_DIR}/include")
  target_link_libraries(${BINARY_NAME} PRIVATE "${WINSPARKLE_LIB_DIR}/WinSparkle.lib")
  target_compile_definitions(${BINARY_NAME} PRIVATE
    AIR_DIRECT_DISTRIBUTION
    "AIR_APPCAST_URL=\"${AIR_APPCAST_URL}\""
    "AIR_WINSPARKLE_PUBLIC_KEY=\"${AIR_WINSPARKLE_PUBLIC_KEY}\"")
  install(FILES "${WINSPARKLE_LIB_DIR}/WinSparkle.dll"
    DESTINATION "${INSTALL_BUNDLE_LIB_DIR}"
    COMPONENT Runtime)
endif()

if(PLUGIN_BUNDLED_LIBRARIES)
  install(FILES "${PLUGIN_BUNDLED_LIBRARIES}"
    DESTINATION "${INSTALL_BUNDLE_LIB_DIR}"
    COMPONENT Runtime)
endif()

# Copy the native assets provided by the build.dart from all packages.
set(NATIVE_ASSETS_DIR "${PROJECT_BUILD_DIR}native_assets/windows/")
install(DIRECTORY "${NATIVE_ASSETS_DIR}"
  DESTINATION "${INSTALL_BUNDLE_LIB_DIR}"
  COMPONENT Runtime)

# Fully re-copy the assets directory on each build to avoid having stale files
# from a previous install.
set(FLUTTER_ASSET_DIR_NAME "flutter_assets")
install(CODE "
  file(REMOVE_RECURSE \"${INSTALL_BUNDLE_DATA_DIR}/${FLUTTER_ASSET_DIR_NAME}\")
  " COMPONENT Runtime)
install(DIRECTORY "${PROJECT_BUILD_DIR}/${FLUTTER_ASSET_DIR_NAME}"
  DESTINATION "${INSTALL_BUNDLE_DATA_DIR}" COMPONENT Runtime)

# Install the AOT library on non-Debug builds only.
install(FILES "${AOT_LIBRARY}" DESTINATION "${INSTALL_BUNDLE_DATA_DIR}"
  CONFIGURATIONS Profile;Release
  COMPONENT Runtime)
