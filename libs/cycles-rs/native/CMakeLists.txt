# Built inside the Cycles tree (see ../patches) so it inherits Cycles' targets and settings.
add_library(cycles_rs SHARED bridge.cpp bridge.h)
target_include_directories(cycles_rs PRIVATE ${CMAKE_SOURCE_DIR}/src)
target_link_libraries(cycles_rs PRIVATE ${LIB})
set_target_properties(cycles_rs PROPERTIES
  CXX_VISIBILITY_PRESET hidden
  INSTALL_NAME_DIR "@rpath")
install(TARGETS cycles_rs DESTINATION ${CMAKE_INSTALL_PREFIX})
