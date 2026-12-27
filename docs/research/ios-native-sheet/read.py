import sys
for f in sys.argv[1:]:
    r=[list(map(float,l.split())) for l in open(f).read().split("\n")[1:] if l]
    late=[round((b[0]-a[0])*60)-1 for a,b in zip(r,r[1:])]
    moving=[i for i in range(1,len(r)) if abs(r[i][5]-r[i-1][5])>.05 ]
    nm=[i for i in range(1,len(r)) if abs(r[i][3]-r[i-1][3])>.05 ]
    sm=[i for i in range(1,len(r)) if abs(r[i][7]-r[i-1][7])>.05 ]
    def rng(ix):
        if not ix: return "none"
        a,b=ix[0],ix[-1]
        return f"{r[a][0]-r[0][0]:.2f}-{r[b][0]-r[0][0]:.2f}s missed={sum(late[a-1:b])}/{b-a+1+sum(late[a-1:b])} nbframes={r[b][4]-r[a-1][4]:.0f} sheetframes={r[b][8]-r[a-1][8]:.0f} layouts={r[b][9]-r[a-1][9]:.0f}"
    print(f.split('/')[-1],"refreshes",len(r),"missed all",sum(late),"longest",max(late)+1)
    print("   sheet moves",rng(moving),"top",min(x[5] for x in r),max(x[5] for x in r),"end",r[-1][5:8])
    print("   notebook",rng(nm),r[0][3],r[-1][3],"| content",rng(sm),r[0][7],max(x[7] for x in r),r[-1][7])
