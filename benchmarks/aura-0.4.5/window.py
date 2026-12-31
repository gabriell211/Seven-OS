"""Mesmas regras durante a coleta e durante a conferência."""
from statistics import median

def samples(lines):
    for line in lines:
        parts=line.split()
        if len(parts)<2:
            continue
        if parts[1]=='MEASURE':
            return
        if parts[1]=='MEM' and len(parts)>=14:
            t=float(parts[0])
            total,avail,swap=map(int,parts[3:6])
            ticks=list(map(int,parts[6:14]))
            yield (t,(total-avail)/1024,swap/1024,sum(ticks),ticks[3])

def periods(lines,ready):
    seq=[s for s in samples(lines) if s[0]>=ready+60]
    for a in range(len(seq)-5):
        w=seq[a:a+6]
        dt=w[-1][3]-w[0][3]
        if dt<=0:
            continue
        idle=(w[-1][4]-w[0][4])/dt
        yield {'start':w[0][0], 'end':w[-1][0], 'ram':median(z[1] for z in w),
               'swap':max(z[2] for z in w),'cpu_idle':100*idle}

def choose(lines,ready):
    for w in periods(lines,ready):
        if w['cpu_idle']>=80:
            return w
    return None
