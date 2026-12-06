#!/usr/bin/env python3
"""Compares two state logs column by column. usage: cmp_h.py <a> <b>"""
import sys
def read(p):
    h={};other=[]
    for l in open(p,errors="replace"):
        x=l.split()
        if x[0]=="H":
            h[int(x[1])]=(x[2],x[3],x[4],x[5].split("=")[1],x[6].split("=")[1])
        else: other.append(l)
    return h,other
a,oa=read(sys.argv[1]); b,ob=read(sys.argv[2])
print("frames",len(a),len(b),"last",max(a),max(b),"units+bullets",sum(int(v[1][6:])+int(v[2][8:]) for v in a.values()))
names=["state","units","bullets","lists","ids"]
for i,n in enumerate(names):
    d=[f for f in a if f in b and a[f][i]!=b[f][i]]
    print(f"  {n}: {len(d)} frames differ"+(f", first {min(d)}" if d else ""))
print("  static lines differing:",sum(x!=y for x,y in zip(oa,ob)),"of",len(oa))
for x,y in zip(oa,ob):
    if x!=y: print("   ",x[:130].strip()); print("   ",y[:130].strip()); break
