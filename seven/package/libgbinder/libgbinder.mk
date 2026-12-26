################################################################################
#
# libgbinder
#
################################################################################

LIBGBINDER_VERSION = 1.1.57
LIBGBINDER_SITE = $(call github,mer-hybris,libgbinder,$(LIBGBINDER_VERSION))
LIBGBINDER_LICENSE = BSD-3-Clause
LIBGBINDER_LICENSE_FILES = LICENSE
LIBGBINDER_DEPENDENCIES = host-pkgconf libglib2 libglibutil
LIBGBINDER_INSTALL_STAGING = YES

define LIBGBINDER_BUILD_CMDS
	$(TARGET_CONFIGURE_OPTS) $(MAKE) -C $(@D) KEEP_SYMBOLS=1 release pkgconfig
endef

define LIBGBINDER_INSTALL_STAGING_CMDS
	$(TARGET_MAKE_ENV) $(MAKE) -C $(@D) DESTDIR="$(STAGING_DIR)" install-dev
endef

define LIBGBINDER_INSTALL_TARGET_CMDS
	$(TARGET_MAKE_ENV) $(MAKE) -C $(@D) DESTDIR="$(TARGET_DIR)" install
endef

$(eval $(generic-package))
