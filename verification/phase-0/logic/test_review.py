import unittest
from probe import can_send, management_state, absorb, reduce_debt

class ReviewContracts(unittest.TestCase):
    def test_unabsorbed_debt_stops_even_verified_free(self):
        self.assertFalse(can_send(0,0,0,True,100,False,debt=1))
    def test_free_zero_money_is_finite_valid_budget(self):
        self.assertTrue(can_send(0, 0, 0, True, 100, False))
        for args in [(0,0,1,False,100,False),(0,0,0,False,100,False),
                     (0,0,0,True,0,False),(0,-1,0,True,100,False),
                     (0,0,0,True,100,True)]:
            with self.subTest(args=args): self.assertFalse(can_send(*args))
    def test_waiting_management_resumes_only_prior_intent(self):
        self.assertEqual(management_state('BudgetWaiting',True,1,False),'Running')
        self.assertEqual(management_state('BudgetWaiting',False,1,False),'BudgetWaiting')
        self.assertEqual(management_state('BudgetWaiting',True,1,True),'BudgetWaiting')
        self.assertEqual(management_state('Paused',False,1,False),'Paused')
        self.assertEqual(management_state('BudgetWaiting',True,0,False),'Stopped')
    def test_debt_single_period_not_recharged(self):
        self.assertEqual(absorb(2,[10,10]),([8,10],0))
    def test_debt_many_periods_only_remainder_carried(self):
        self.assertEqual(absorb(25,[10,10,10,10]),([0,0,5,10],0))
    def test_correction_unabsorbed_first_then_refund(self):
        self.assertEqual(reduce_debt(25,10,3),(22,10,0))
        self.assertEqual(reduce_debt(2,2,1),(1,1,1))

if __name__ == '__main__': unittest.main()
