"""Disposable arithmetic/state contract probes; never imported by product code."""
def can_send(cap, balance, reservation, verified_free, agent_left, guarded, debt=0):
    if guarded or debt != 0 or agent_left <= 0 or balance < 0 or cap < 0 or reservation < 0:
        return False
    if reservation == 0:
        return verified_free
    return reservation <= cap and reservation <= balance

def management_state(state, run_intent, active, guarded):
    if active == 0 and state != 'Error':
        return 'Stopped'
    if state == 'BudgetWaiting' and run_intent and active > 0 and not guarded:
        return 'Running'
    return state

def absorb(debt, grants):
    balances=[]
    for grant in grants:
        paid=min(debt,max(0,grant))
        debt-=paid
        balances.append(grant-paid)
    return balances,debt

def reduce_debt(target, absorbed, reduction):
    if not 0 <= reduction <= target or not 0 <= absorbed <= target:
        raise ValueError('invalid debt correction')
    remaining=target-absorbed
    refund=max(0,reduction-remaining)
    return target-reduction,absorbed-refund,refund
