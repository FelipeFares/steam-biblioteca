#!/usr/bin/env python3
"""Liga um controle virtual como o que a Steam cria no Steam Deck e aperta botões de tempos em tempos."""
import sys
import time

from evdev import AbsInfo, UInput, ecodes as e

stick = AbsInfo(0, -32768, 32767, 16, 128, 0)
hat = AbsInfo(0, -1, 1, 0, 0, 0)
keys = [e.BTN_A, e.BTN_B, e.BTN_X, e.BTN_Y, e.BTN_TL, e.BTN_TR, e.BTN_SELECT, e.BTN_START, e.BTN_MODE, e.BTN_THUMBL, e.BTN_THUMBR]
trigger = AbsInfo(0, 0, 255, 0, 0, 0)
axes = [(e.ABS_X, stick), (e.ABS_Y, stick), (e.ABS_Z, trigger), (e.ABS_RX, stick), (e.ABS_RY, stick), (e.ABS_RZ, trigger), (e.ABS_HAT0X, hat), (e.ABS_HAT0Y, hat)]
pad = UInput({e.EV_KEY: keys, e.EV_ABS: axes}, name="Microsoft X-Box 360 pad", vendor=0x045E, product=0x028E, version=0x110, bustype=e.BUS_USB)
print("controle virtual ligado", flush=True)
time.sleep(float(sys.argv[1]))
# B fecha a janela que o app abre quando não acha a Steam
for value in (1, 0):
    pad.write(e.EV_KEY, e.BTN_B, value)
    pad.syn()
    time.sleep(0.3)
for _ in range(6):
    for value in (1, 0):
        pad.write(e.EV_ABS, e.ABS_HAT0Y, value)
        pad.syn()
        time.sleep(0.2)
time.sleep(60)
