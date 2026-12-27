open() { sc notify sheet "${1:-ours}"; sleep 1.3; }
close() { sc notify sheetclose; sleep 1.2; }
sc launch app
for mode in ours large both; do
  open $mode; rec 50-$mode-focus 4 tap:300,665; shot 50-$mode-focus
  rec 51-$mode-type 6 wait:0.2 soft:hello; shot 51-$mode-type
  rec 52-$mode-notebook 3 drag:0.05,0.5,0.0,200,90,200,180; shot 52-$mode-notebook
  rec 53-$mode-content 3 drag:0.05,0.5,0.3,60,480,60,300; shot 53-$mode-content
  close
done
for n in 1 2 3 4 5; do
  (sleep 0.5; sc notify sheet ours) & rec 54-open-$n 2 wait:0.1; wait %1 2>/dev/null
  (sleep 0.5; sc notify sheetclose) & rec 55-close-$n 2 wait:0.1; wait %1 2>/dev/null
done
open; rec 56-tap-notebook 3 tap:200,300; shot 56-tap-notebook
close
