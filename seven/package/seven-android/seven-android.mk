################################################################################
#
# seven-android
#
################################################################################

SEVEN_ANDROID_VERSION = 0.1.0
SEVEN_ANDROID_SITE = $(BR2_EXTERNAL_SEVEN_PATH)/package/seven-android/files
SEVEN_ANDROID_SITE_METHOD = local
SEVEN_ANDROID_LICENSE = MIT
SEVEN_ANDROID_LICENSE_FILES = LICENSE
SEVEN_ANDROID_DEPENDENCIES = qt6base qt6declarative qt6svg libarchive ca-certificates qemu android-tools e2fsprogs
SEVEN_ANDROID_CONF_OPTS += -DSEVEN_ICONS=$(BR2_EXTERNAL_SEVEN_PATH)/package/seven-desktop/files/icons

$(eval $(cmake-package))
