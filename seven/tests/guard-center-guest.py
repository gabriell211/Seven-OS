"""Exercise the installed GTK client, service and images on Seven Wayland in the QA VM."""
import os
from pathlib import Path
import runpy
import time

if (os.getuid() != 1000 or 'seven.qa=install' not in Path('/proc/cmdline').read_text().split()
        or Path('/sys/class/dmi/id/product_name').read_text().strip() != 'SevenOS-Disposable'):
    raise SystemExit('Only for the isolated installer guest')

os.environ.update(HOME='/home/seven', XDG_RUNTIME_DIR='/run/seven', GDK_BACKEND='wayland',
                  WAYLAND_DISPLAY='wayland-0', XDG_SESSION_TYPE='wayland', XDG_CURRENT_DESKTOP='Seven')
ui=runpy.run_path('/usr/bin/seven-guard-center')['main'].__globals__
deadline=time.monotonic()+1500
while time.monotonic()<deadline:
    data=ui['request']('status')
    if data.get('engine') and data.get('gate') and data.get('realtime'):
        break
    time.sleep(7)
else:
    raise RuntimeError('Seven Guard failed to initialize')
assert data.get('update_available') is False
for picture in ('hero','hero-warn','hero-off','hero-scan','vault','network','home','history','activity','help'):
    assert ui['picture'](picture, 40)
Gtk,GLib=ui['Gtk'],ui['GLib']
class VisibleCenter(ui['Center']):
    def __init__(self):
        global center
        super().__init__()
        center = self
        GLib.timeout_add_seconds(3, visible)
        GLib.timeout_add_seconds(95, close)
ui['Center'] = VisibleCenter
state=[]
def visible():
    if not center.data:
        return True
    print("SEVEN_CENTER_SHOWN",center.headline.get_text(),flush=True)
    state.append(center.window.get_mapped() and not center.window.get_decorated()
                 and center.hero_picture.get_pixbuf() is not None)
    # No manual status action is needed. Check the next successful background
    # refresh, independently of the separate signature update control.
    assert not hasattr(center, 'refresh_button')
    assert center.data.get('update_available') is False
    assert not center.update.get_visible()
    GLib.timeout_add_seconds(2, refreshed, center.last)
    return False
def refreshed(previous):
    if not center.data or center.last <= previous:
        return True
    assert center.data.get('update_available') is False
    assert not center.update.get_visible()
    print("SEVEN_CENTER_OFFLINE_NO_UPDATE_OK", flush=True)
    print("SEVEN_CENTER_AUTO_REFRESH_OK", flush=True)
    state.append(True)
    GLib.timeout_add_seconds(8, close)
    return False
def close():
    center.window.destroy()
    return False
ui['main']()
assert state == [True, True]
print('SEVEN_CENTER_OK',flush=True)
