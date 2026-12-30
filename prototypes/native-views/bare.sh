taps=""; for d in 0 10 20 30 40 45 50 60; do taps="$taps tapsapart:150,300,$d,0.1 wait:1"; done
gaps=""; for g in 0.15 0.2 0.25 0.3 0.35 0.4 0.5; do gaps="$gaps tapsapart:150,300,0,$g wait:1"; done
run bare "CONTEST=off" maybe:Continue post:bare wait:1 $taps $gaps timeddrag:0.2,1.6,0.2,200,560,200,520 wait:1 timeddrag:0.2,1.6,0.2,200,700,200,660 wait:1 timeddrag:0.2,1.6,0.2,200,700,240,700 wait:1
