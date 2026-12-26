################################################################################
#
# libglibutil
#
################################################################################

LIBGLIBUTIL_VERSION = 1.0.83
LIBGLIBUTIL_SITE = $(call github,sailfishos,libglibutil,$(LIBGLIBUTIL_VERSION))
LIBGLIBUTIL_LICENSE = BSD-3-Clause
LIBGLIBUTIL_LICENSE_FILES = LICENSE
LIBGLIBUTIL_DEPENDENCIES = host-pkgconf libglib2
LIBGLIBUTIL_INSTALL_STAGING = YES

define LIBGLIBUTIL_BUILD_CMDS
	$(TARGET_CONFIGURE_OPTS) $(MAKE) -C $(@D) KEEP_SYMBOLS=1 release pkgconfig
endef

define LIBGLIBUTIL_INSTALL_STAGING_CMDS
	$(TARGET_MAKE_ENV) $(MAKE) -C $(@D) DESTDIR="$(STAGING_DIR)" install-dev
endef

define LIBGLIBUTIL_INSTALL_TARGET_CMDS
	$(TARGET_MAKE_ENV) $(MAKE) -C $(@D) DESTDIR="$(TARGET_DIR)" install
endef

$(eval $(generic-package))
