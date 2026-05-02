use anchor_lang::prelude::*;

declare_id!("5UfAfjSnwEc6fsdfyS8ModqgR6turpwcGEQzH9zH2Ux5");

#[program]
pub mod sponsorchain_program {
    use super::*;

    pub fn create_contract(
        ctx: Context<CreateContract>,
        contract_id: u64,
        target_result: u64,
        amount: u64,
    ) -> Result<()> {
        let contract = &mut ctx.accounts.contract;
        contract.sponsor = ctx.accounts.sponsor.key();
        contract.rider = ctx.accounts.rider.key();
        contract.authority = ctx.accounts.authority.key();
        contract.contract_id = contract_id;
        contract.target_result = target_result;
        contract.amount = amount;
        contract.status = ContractStatus::Active;

        let cpi_context = CpiContext::new(
            ctx.accounts.system_program.to_account_info(),
            anchor_lang::system_program::Transfer {
                from: ctx.accounts.sponsor.to_account_info(),
                to: ctx.accounts.contract.to_account_info(),
            },
        );
        anchor_lang::system_program::transfer(cpi_context, amount)?;

        msg!("Contract created! {} SOL locked.", amount);
        Ok(())
    }

    pub fn submit_result(
        ctx: Context<SubmitResult>,
        actual_result: u64,
    ) -> Result<()> {
        let contract = &mut ctx.accounts.contract;
        require!(
            contract.status == ContractStatus::Active,
            SponsorError::ContractNotActive
        );
        require!(
            ctx.accounts.authority.key() == contract.authority,
            SponsorError::Unauthorized
        );
        contract.actual_result = actual_result;
        contract.status = ContractStatus::ResultSubmitted;
        msg!("Result submitted: {}", actual_result);
        Ok(())
    }

    pub fn release_payment(ctx: Context<ReleasePayment>) -> Result<()> {
        let contract = &mut ctx.accounts.contract;
        require!(
            contract.status == ContractStatus::ResultSubmitted,
            SponsorError::ResultNotSubmitted
        );

        let amount = contract.amount;

        if contract.actual_result <= contract.target_result {
            **contract.to_account_info().try_borrow_mut_lamports()? -= amount;
            **ctx.accounts.rider.try_borrow_mut_lamports()? += amount;
            contract.status = ContractStatus::PaidOut;
            msg!("Condition met! Payment of {} sent to rider.", amount);
        } else {
            **contract.to_account_info().try_borrow_mut_lamports()? -= amount;
            **ctx.accounts.sponsor.try_borrow_mut_lamports()? += amount;
            contract.status = ContractStatus::Refunded;
            msg!("Condition not met. {} refunded to sponsor.", amount);
        }

        Ok(())
    }
}

#[derive(Accounts)]
#[instruction(contract_id: u64)]
pub struct CreateContract<'info> {
    #[account(
        init,
        payer = sponsor,
        space = 8 + SponsorContract::LEN,
        seeds = [b"contract", sponsor.key().as_ref(), &contract_id.to_le_bytes()],
        bump
    )]
    pub contract: Account<'info, SponsorContract>,
    #[account(mut)]
    pub sponsor: Signer<'info>,
    #[account(mut)]
    pub rider: AccountInfo<'info>,
    #[account(mut)]
    pub authority: AccountInfo<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct SubmitResult<'info> {
    #[account(mut)]
    pub contract: Account<'info, SponsorContract>,
    pub authority: Signer<'info>,
}

#[derive(Accounts)]
pub struct ReleasePayment<'info> {
    #[account(mut)]
    pub contract: Account<'info, SponsorContract>,
    #[account(mut)]
    pub sponsor: AccountInfo<'info>,
    #[account(mut)]
    pub rider: AccountInfo<'info>,
}

#[account]
pub struct SponsorContract {
    pub sponsor: Pubkey,
    pub rider: Pubkey,
    pub authority: Pubkey,
    pub contract_id: u64,
    pub target_result: u64,
    pub actual_result: u64,
    pub amount: u64,
    pub status: ContractStatus,
}

impl SponsorContract {
    pub const LEN: usize = 32 + 32 + 32 + 8 + 8 + 8 + 8 + 1;
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, PartialEq)]
pub enum ContractStatus {
    Active,
    ResultSubmitted,
    PaidOut,
    Refunded,
}

#[error_code]
pub enum SponsorError {
    #[msg("Contract is not active")]
    ContractNotActive,
    #[msg("You are not authorized")]
    Unauthorized,
    #[msg("Result has not been submitted yet")]
    ResultNotSubmitted,
}