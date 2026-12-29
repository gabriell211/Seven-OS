################################################################################
#
# seven-android
#
################################################################################

SEVEN_ANDROID_VERSION = 0.2.0
SEVEN_ANDROID_SITE = $(BR2_EXTERNAL_SEVEN_PATH)/package/seven-android/files
SEVEN_ANDROID_SITE_METHOD = local
SEVEN_ANDROID_LICENSE = MIT
SEVEN_ANDROID_LICENSE_FILES = LICENSE
SEVEN_ANDROID_DEPENDENCIES = qt6base libarchive ca-certificates waydroid

$(eval $(cmake-package))
