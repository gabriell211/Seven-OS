# Wine 11 treats Buildroot's generic --disable-nls as a request to omit
# its Windows character tables, including l_intl.nls needed by wineserver.
# Override only the target package, independently of gettext and host Wine.
ifeq ($(BR2_PACKAGE_WINE),y)
WINE_CONF_OPTS += --enable-nls
endif

# Seven OS Buildroot external packages.
include $(sort $(wildcard $(BR2_EXTERNAL_SEVEN_PATH)/package/*/*.mk))
