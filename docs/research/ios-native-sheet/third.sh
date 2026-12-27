open() { sc notify sheet "${1:-ours}"; sleep 1.3; }
close() { sc notify sheetclose; sleep 1; }
sc launch app
up=drag:0.05,0.5,0.4,60,800,60,600
for kind in ours plain; do
  open $kind; hid $up wait:1; rec 20-$kind-slow-back-from-600 5 drag:0.05,1.5,0.6,60,600,60,860; close
  open $kind; hid $up wait:1; rec 21-$kind-quick-back-from-600 4 drag:0.05,0.4,0.3,60,600,60,860; close
  open $kind; hid $up wait:1; rec 22-$kind-slow-back-from-700 5 drag:0.05,1.5,0.6,60,700,60,860; close
  open $kind; hid $up wait:1; rec 23-$kind-back-wide 5 drag:0.05,1.0,0.6,385,640,385,860; close
  open $kind; hid drag:0.05,0.2,0.4,60,630,60,860; sleep 1.5; close
  open $kind; rec 24-$kind-flick 3 drag:0.02,0.15,0.0,60,625,60,800; close
done
