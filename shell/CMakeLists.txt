cmake_minimum_required(VERSION 3.22)
project(skew-shell LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)
set(CMAKE_AUTORCC ON)

find_package(PkgConfig REQUIRED)
pkg_check_modules(WAYLAND_CLIENT REQUIRED wayland-client)
find_program(WAYLAND_SCANNER wayland-scanner REQUIRED)

find_package(Qt6 REQUIRED COMPONENTS Core Gui Qml Quick QuickControls2 Svg WaylandClient DBus)

set(HAVE_LAYERSHELLQT6 0)
find_package(LayerShellQt QUIET)
if(LayerShellQt_FOUND AND LayerShellQt_VERSION VERSION_GREATER_EQUAL "6.0")
    message(STATUS "skew-shell: using LayerShellQt ${LayerShellQt_VERSION}")
    set(HAVE_LAYERSHELLQT6 1)
else()
    message(STATUS "skew-shell: using Qt6::WaylandClientPrivate wlr-layer-shell fallback")
endif()

# polkit authentication agent (optional). Debian 13 ships PolkitQt6-1 in
# libpolkit-qt6-1-dev; without it skew-shell builds without the agent.
find_package(PolkitQt6-1 QUIET)
set(HAVE_POLKIT 0)
if(PolkitQt6-1_FOUND)
    set(HAVE_POLKIT 1)
    message(STATUS "skew-shell: building the polkit authentication agent (PolkitQt6-1 ${PolkitQt6-1_VERSION})")
else()
    message(STATUS "skew-shell: PolkitQt6-1 not found; building without the polkit authentication agent")
endif()

set(PROTO_DIR "${CMAKE_CURRENT_SOURCE_DIR}/../protocols")
set(GEN_DIR "${CMAKE_CURRENT_BINARY_DIR}/generated")
file(MAKE_DIRECTORY "${GEN_DIR}")

function(add_wayland_protocol NAME XML_FILE)
    set(HDR "${GEN_DIR}/${NAME}-client-protocol.h")
    set(SRC "${GEN_DIR}/${NAME}-protocol.c")
    add_custom_command(
        OUTPUT "${HDR}"
        COMMAND "${WAYLAND_SCANNER}" client-header "${XML_FILE}" "${HDR}"
        DEPENDS "${XML_FILE}"
        VERBATIM
    )
    add_custom_command(
        OUTPUT "${SRC}"
        COMMAND "${WAYLAND_SCANNER}" private-code "${XML_FILE}" "${SRC}"
        DEPENDS "${XML_FILE}"
        VERBATIM
    )
    set(${NAME}_HDR "${HDR}" PARENT_SCOPE)
    set(${NAME}_SRC "${SRC}" PARENT_SCOPE)
endfunction()

add_wayland_protocol(skew-shell-v1 "${PROTO_DIR}/skew-shell-v1.xml")
add_wayland_protocol(wlr-layer-shell-unstable-v1 "${PROTO_DIR}/wlr-layer-shell-unstable-v1.xml")
pkg_get_variable(WAYLAND_PROTOCOLS_DIR wayland-protocols pkgdatadir)
add_wayland_protocol(xdg-shell "${WAYLAND_PROTOCOLS_DIR}/stable/xdg-shell/xdg-shell.xml")

# Forma for Qt: tokens, springs and the branding SVG provider, shared by
# skew-shell and skew-control so both draw identically.
add_library(skew-forma-qt STATIC
    src/FormaTokens.h
    src/FormaTokens.cpp
    src/FormaSpring.h
    src/FormaSpring.cpp
    src/SkewSvgProvider.h
    src/SkewSvgProvider.cpp
)
target_include_directories(skew-forma-qt PUBLIC "${CMAKE_CURRENT_SOURCE_DIR}/src")
target_link_libraries(skew-forma-qt PUBLIC Qt6::Core Qt6::Gui Qt6::Qml Qt6::Quick Qt6::Svg)

set(SOURCES
    src/main.cpp
    src/SkewShellClient.h
    src/SkewShellClient.cpp
    src/LayerWindow.h
    src/LayerWindow.cpp
    src/DesktopEntryScanner.h
    src/DesktopEntryScanner.cpp
    src/AppIconProvider.h
    src/AppIconProvider.cpp
    src/SearchModel.h
    src/SearchModel.cpp
    src/WinBoatApps.cpp
    src/SessionActions.h
    src/SessionActions.cpp
    src/DockAppsModel.h
    src/DockAppsModel.cpp
    src/NotificationServer.h
    src/NotificationServer.cpp
    resources.qrc
    "${skew-shell-v1_HDR}"
    "${skew-shell-v1_SRC}"
)

if(HAVE_POLKIT)
    list(APPEND SOURCES src/PolkitAgent.h src/PolkitAgent.cpp)
endif()

add_executable(skew-shell ${SOURCES})

target_include_directories(skew-shell PRIVATE
    "${CMAKE_CURRENT_SOURCE_DIR}/src"
    "${GEN_DIR}"
    ${WAYLAND_CLIENT_INCLUDE_DIRS}
)

target_compile_definitions(skew-shell PRIVATE HAVE_LAYERSHELLQT6=${HAVE_LAYERSHELLQT6})

if(HAVE_POLKIT)
    target_compile_definitions(skew-shell PRIVATE SKEW_HAVE_POLKIT=1)
    target_link_libraries(skew-shell PRIVATE PolkitQt6-1::Agent)
endif()

target_link_libraries(skew-shell PRIVATE
    skew-forma-qt
    Qt6::Core
    Qt6::Gui
    Qt6::GuiPrivate
    Qt6::Qml
    Qt6::Quick
    Qt6::QuickControls2
    Qt6::Svg
    Qt6::WaylandClient
    Qt6::DBus
    ${WAYLAND_CLIENT_LIBRARIES}
)

if(HAVE_LAYERSHELLQT6)
    target_link_libraries(skew-shell PRIVATE LayerShellQt::Interface)
else()
    add_library(skew-layer-shell MODULE
        src/WaylandLayerShellPlugin.cpp
        src/skew-layer-shell.json
        "${wlr-layer-shell-unstable-v1_HDR}"
        "${wlr-layer-shell-unstable-v1_SRC}"
        "${xdg-shell_HDR}"
        "${xdg-shell_SRC}"
    )
    target_include_directories(skew-layer-shell PRIVATE
        "${CMAKE_CURRENT_SOURCE_DIR}/src"
        "${GEN_DIR}"
        ${WAYLAND_CLIENT_INCLUDE_DIRS}
    )
    target_link_libraries(skew-layer-shell PRIVATE
        Qt6::Core
        Qt6::Gui
        Qt6::WaylandClient
        Qt6::WaylandClientPrivate
        ${WAYLAND_CLIENT_LIBRARIES}
    )
    set_target_properties(skew-layer-shell PROPERTIES
        LIBRARY_OUTPUT_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}/wayland-shell-integration"
    )
    install(TARGETS skew-layer-shell LIBRARY DESTINATION lib/qt6/plugins/wayland-shell-integration)
endif()

install(TARGETS skew-shell RUNTIME DESTINATION bin)
# Optional installs from the Install tab of Super+Space search (pkexec, polkit).
install(PROGRAMS data/skew-get DESTINATION lib/skew)
install(FILES data/org.skewlinux.get.policy DESTINATION share/polkit-1/actions)

# Skew Control (settings app): an ordinary Qt Quick window on the same Forma
# components, themed over org.skewlinux.Theme1.
add_library(skew-updates STATIC src/control/UpdatesClient.h src/control/UpdatesClient.cpp)
target_include_directories(skew-updates PUBLIC "${CMAKE_CURRENT_SOURCE_DIR}/src/control")
target_link_libraries(skew-updates PUBLIC Qt6::Core)

# Debian 13 provides PackageKitQt6 in libpackagekitqt6-dev.
find_package(PackageKitQt6 QUIET)
if(PackageKitQt6_FOUND)
    message(STATUS "skew-control: building Updates with PackageKitQt6 ${PackageKitQt6_VERSION}")
    target_compile_definitions(skew-updates PRIVATE SKEW_HAVE_PACKAGEKIT=1)
    target_link_libraries(skew-updates PRIVATE PK::packagekitqt6)
else()
    message(STATUS "skew-control: PackageKitQt6 not found; building without Updates")
endif()

include(CTest)
if(BUILD_TESTING)
    find_package(Qt6Test QUIET)
    if(TARGET Qt6::Test)
        add_executable(winboat-test tests/WinBoatAppsTest.cpp src/WinBoatApps.cpp)
        target_include_directories(winboat-test PRIVATE src)
        target_link_libraries(winboat-test PRIVATE Qt6::Core Qt6::Test)
        add_test(NAME winboat-apps COMMAND winboat-test)
        add_executable(session-actions-test tests/SessionActionsTest.cpp src/SessionActions.cpp src/SessionActions.h)
        target_include_directories(session-actions-test PRIVATE src)
        target_compile_definitions(session-actions-test PRIVATE SKEW_TEST_GET_PATH="${CMAKE_CURRENT_SOURCE_DIR}/data/skew-get")
        target_link_libraries(session-actions-test PRIVATE Qt6::Core Qt6::DBus Qt6::Test)
        add_test(NAME session-actions COMMAND session-actions-test)
        add_executable(app-icon-provider-test tests/AppIconProviderTest.cpp src/AppIconProvider.cpp src/DesktopEntryScanner.cpp)
        target_include_directories(app-icon-provider-test PRIVATE src)
        target_link_libraries(app-icon-provider-test PRIVATE skew-forma-qt Qt6::Core Qt6::Gui Qt6::Quick Qt6::Test)
        target_compile_definitions(app-icon-provider-test PRIVATE SKEW_SHELL_SOURCE_DIR="${CMAKE_CURRENT_SOURCE_DIR}")
        add_test(NAME app-icon-provider COMMAND app-icon-provider-test)
        set_tests_properties(app-icon-provider PROPERTIES ENVIRONMENT "QT_QPA_PLATFORM=offscreen")
        add_executable(updates-test tests/UpdatesClientTest.cpp)
        target_link_libraries(updates-test PRIVATE skew-updates Qt6::Test)
        if(PackageKitQt6_FOUND)
            target_compile_definitions(updates-test PRIVATE SKEW_HAVE_PACKAGEKIT=1)
            target_link_libraries(updates-test PRIVATE PK::packagekitqt6)
        endif()
        add_test(NAME updates COMMAND updates-test)
    endif()
endif()

add_executable(skew-control
    src/control/main.cpp
    src/control/ThemeClient.h
    src/control/ThemeClient.cpp
    src/control/SettingsClient.h
    src/control/SettingsClient.cpp
    control.qrc
)
target_include_directories(skew-control PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/src/control")
target_link_libraries(skew-control PRIVATE skew-forma-qt skew-updates Qt6::Core Qt6::Gui Qt6::Qml Qt6::Quick
    Qt6::QuickControls2 Qt6::DBus)
install(TARGETS skew-control RUNTIME DESTINATION bin)
install(FILES data/org.skewlinux.Control.desktop DESTINATION share/applications)

# Skew Studio (M8): the graphical front end of the `skew` CLI. What it reads
# from the CLI is parsed in a small library so it can be tested without a UI.
add_library(skew-studio-output STATIC src/studio/StudioOutput.h src/studio/StudioOutput.cpp)
target_include_directories(skew-studio-output PUBLIC "${CMAKE_CURRENT_SOURCE_DIR}/src/studio")
target_link_libraries(skew-studio-output PUBLIC Qt6::Core)
if(TARGET Qt6::Test)
    add_executable(studio-output-test tests/StudioOutputTest.cpp)
    target_link_libraries(studio-output-test PRIVATE skew-studio-output Qt6::Test)
    add_test(NAME studio-output COMMAND studio-output-test)
endif()

add_executable(skew-studio
    src/studio/main.cpp
    src/studio/StudioController.h
    src/studio/StudioController.cpp
    src/control/ThemeClient.h
    src/control/ThemeClient.cpp
    studio.qrc
)
target_include_directories(skew-studio PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/src/control")
target_link_libraries(skew-studio PRIVATE skew-forma-qt skew-studio-output Qt6::Core Qt6::Gui Qt6::Qml
    Qt6::Quick Qt6::QuickControls2 Qt6::DBus)
install(TARGETS skew-studio RUNTIME DESTINATION bin)
install(FILES data/skew-studio.desktop DESTINATION share/applications)

# Skew Packages: find, install and remove Debian packages through PackageKit
# (the "Packages" entry in the Install tab of Super+Space search).
add_library(skew-packages-client STATIC src/packages/PackagesClient.h src/packages/PackagesClient.cpp)
target_include_directories(skew-packages-client PUBLIC "${CMAKE_CURRENT_SOURCE_DIR}/src/packages")
target_link_libraries(skew-packages-client PUBLIC Qt6::Core)
if(PackageKitQt6_FOUND)
    target_compile_definitions(skew-packages-client PRIVATE SKEW_HAVE_PACKAGEKIT=1)
    target_link_libraries(skew-packages-client PRIVATE PK::packagekitqt6)
endif()
if(TARGET Qt6::Test)
    add_executable(packages-client-test tests/PackagesClientTest.cpp)
    target_link_libraries(packages-client-test PRIVATE skew-packages-client Qt6::Test)
    if(PackageKitQt6_FOUND)
        target_compile_definitions(packages-client-test PRIVATE SKEW_HAVE_PACKAGEKIT=1)
    endif()
    add_test(NAME packages-client COMMAND packages-client-test)
endif()

add_executable(skew-packages
    src/packages/main.cpp
    src/control/ThemeClient.h
    src/control/ThemeClient.cpp
    packages.qrc
)
target_include_directories(skew-packages PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/src/control")
target_link_libraries(skew-packages PRIVATE skew-forma-qt skew-packages-client Qt6::Core Qt6::Gui Qt6::Qml
    Qt6::Quick Qt6::QuickControls2 Qt6::DBus)
install(TARGETS skew-packages RUNTIME DESTINATION bin)
install(FILES data/skew-packages.desktop DESTINATION share/applications)
