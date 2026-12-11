#!/bin/sh
# Après la construction du système (CD-PIS-001, CD-PIS-003).
set -e
TARGET_DIR="$1"

# point de montage de RUSTYCPC ; configuration du son écrite au démarrage par rusty-init
mkdir -p "$TARGET_DIR/media/rusty-cpc"
ln -sf ../run/asound.conf "$TARGET_DIR/etc/asound.conf"

# CD-PIS-003 : les pilotes utiles au démarrage sont bien intégrés au noyau
config=$(ls -d "$BUILD_DIR"/linux-*/.config 2>/dev/null | grep -v headers | head -n1)
if [ -n "$config" ]; then
	for opt in SQUASHFS SQUASHFS_LZ4 VFAT_FS DRM_VC4 I2C_BRCMSTB SND_SOC USB_HID INPUT_EVDEV JOYSTICK_XPAD HID_PLAYSTATION MMC_SDHCI_IPROC PCIE_BRCMSTB; do
		if ! grep -q "^CONFIG_$opt=y" "$config"; then
			echo "post-build : CONFIG_$opt n'est pas intégré au noyau ($config)" >&2
			exit 1
		fi
	done
fi
