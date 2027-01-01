GENESIS_OUT ?= out
# A bateria histórica espera interação direta com a sessão. Manter
# esse binário de teste em outra pasta, fora do caminho da ISO normal.
ifneq ($(filter laboratorio vm check windows sites musl musl-offline validar matrix,$(MAKECMDGOALS)),)
ifneq ($(filter iso all estrutura,$(MAKECMDGOALS)),)
$(error Execute o ensaio de laboratório separadamente da montagem de instalação)
endif
ifneq ($(notdir $(GENESIS_OUT)),laboratorio)
override GENESIS_OUT := $(GENESIS_OUT)/laboratorio
endif
export GENESIS_LAB := 1
else
export GENESIS_LAB := 0
endif
export GENESIS_OUT

.PHONY: all iso estrutura laboratorio check unit vm samples matrix windows sites stable musl musl-offline validar
all: iso

iso:
	env -u GENESIS_KERNEL GENESIS_INSTALLER=1 GENESIS_LAB=0 bash tools/image.sh

estrutura: unit iso
	python3 -B tools/test_seven_disk.py
	python3 -B tools/test_pack_gpt.py
	python3 -B tools/check_capsule.py
	python3 -B tools/setup_gpt_checks.py
	python3 -B tools/dual_disks.py
	python3 -B tools/first_run_checks.py
	python3 -B tools/first_clicks.py --energia
	python3 -B tools/session_checks.py
	python3 -B tools/locked_checks.py
	python3 -B tools/account_checks.py
	python3 -B tools/folder_views.py
	python3 -B tools/setup_checks.py
	python3 -B tools/setup_sizes.py
	python3 -B tools/install_reject.py
	python3 -B tools/zfs_checks.py
	python3 -B tools/zfs_stress.py
	python3 -B tools/zfs_regression.py
	python3 -B tools/zfs_large.py
	python3 -B tools/structure_report.py

laboratorio:
	bash tools/image.sh

unit:
	mkdir -p "$(GENESIS_OUT)"
	cargo fmt --all -- --check
	cargo clippy --offline --locked --tests -- -D warnings
	bash tools/kernel.sh clippy
	cargo test --locked --offline > "$(GENESIS_OUT)/testes.log" || { cat "$(GENESIS_OUT)/testes.log"; exit 1; }
	tail -3 "$(GENESIS_OUT)/testes.log"
	python3 -B tests/android/build.py --check

vm: laboratorio
	python3 -B tools/check.py
	python3 -B tools/file_checks.py

check: unit vm

windows: unit laboratorio
	python3 -B tools/win_checks.py
	python3 -B tools/win_heap_checks.py
	python3 -B tools/win_abi_checks.py
	python3 -B tools/win_env_checks.py
	python3 -B tools/win_args_checks.py
	python3 -B tools/win_driver_checks.py
	python3 -B tools/win_reject_checks.py
	GENESIS_KERNEL="$(abspath $(GENESIS_OUT))/genesis.elf" python3 -B tools/compat_checks.py
	python3 -B tools/process_checks.py
	python3 -B tools/install_checks.py
	python3 -B tools/check.py
	python3 -B tools/win_report.py
	cd "$(GENESIS_OUT)" && sha256sum --quiet -c windows.sha256

stable:
	python3 -B tools/test_stable_check.py
	python3 -B tools/get_busybox.py
	python3 -B tools/stable_check.py --report

musl: stable
	$(MAKE) musl-offline

musl-offline: windows
	python3 -B tools/musl_checks.py
	python3 -B tools/musl_report.py
	cd "$(GENESIS_OUT)" && sha256sum --quiet -c elf.sha256

validar: musl
	python3 -B tools/file_checks.py --both
	python3 -B tools/network_checks.py
	python3 -B tools/network_negative.py
	GENESIS_KERNEL="$(abspath $(GENESIS_OUT))/genesis.elf" python3 -B tools/theme_checks.py
	python3 -B tools/uefi_memory.py
	python3 -B tools/install_memory.py
	python3 -B tools/install_reject.py --laboratorio
	python3 -B tools/stable_report.py
	cd "$(GENESIS_OUT)" && sha256sum --quiet -c validacao.sha256

sites: laboratorio
	python3 -B tools/orbit_install_checks.py
	python3 -B tools/orbit_search_apps.py
	python3 -B tools/orbit_offline_apps.py

matrix: check
	bash tools/icons.sh --check
	bash tools/lake.sh --check
	bash tools/orbit_sky.sh --check
	bash tools/orbit_icons.sh --check
	python3 -B tools/icon_checks.py
	python3 -B tools/spaces_checks.py
	python3 -B tools/clock_checks.py
	python3 -B tools/bar_checks.py
	python3 -B tools/settings_checks.py
	python3 -B tools/style_disk_checks.py
	python3 -B tools/sections_checks.py
	python3 -B tools/audio_checks.py
	python3 -B tools/audio_navigation.py
	python3 -B tools/audio_profile_checks.py
	python3 -B tools/idle_checks.py
	python3 -B tools/compat_checks.py
	python3 -B tools/desktop_checks.py
	python3 -B tools/window_checks.py
	python3 -B tools/install_checks.py
	python3 -B tools/resolutions.py
	python3 -B tools/theme_checks.py
	python3 -B tools/process_checks.py
	python3 -B tools/utility_checks.py
	python3 -B tools/network_checks.py
	python3 -B tools/network_negative.py
	python3 -B tools/orbit_motion.py
	python3 -B tools/orbit_motion.py --resolution 1280x720
	python3 -B tools/orbit_control_checks.py
	python3 -B tools/orbit_control_checks.py --resolution 1280x720
	python3 -B tools/orbit_download_checks.py
	python3 -B tools/orbit_voice_check.py
	python3 -B tools/orbit_voice_teach.py
	python3 -B tools/orbit_reading.py
	python3 -B tools/orbit_install_checks.py
	python3 -B tools/orbit_menu_checks.py
	python3 -B tools/orbit_address_checks.py
	python3 -B tools/orbit_top.py
	python3 -B tools/orbit_top.py --resolution 1280x720
	python3 -B tools/report.py

samples:
	sh tests/linux/build.sh
	sh tests/linux/build-c.sh
	python3 -B tests/windows/build.py
	python3 -B tests/windows/build_unicode.py
	python3 -B tests/windows/build_heap.py
	python3 -B tests/windows/abi/build.py
	python3 -B tests/windows/env/build.py
	python3 -B drivers/windows/build.py
	python3 -B tests/android/build.py
