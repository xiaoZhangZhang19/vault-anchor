// ============ 导入 Anchor 框架核心模块 ============
// Anchor 是 Solana 智能合约开发的高级框架，简化了合约开发流程
use anchor_lang::prelude::*;  // 导入 Anchor 预设模块（包含常用类型和宏）
use anchor_lang::system_program::{transfer, Transfer};  // 导入系统程序的转账功能

// ============ 声明程序 ID ============
// 这是合约部署后在 Solana 区块链上的唯一标识符（程序地址）
// 部署时会自动生成，这里硬编码是为了验证程序身份
declare_id!("2qinmB7iyZCSAmc21NfHc2SnCFSeWnegQGE1ceV5BxSN");

// ============ 程序主模块 ============
// #[program] 宏标记这是一个 Anchor 程序，包含所有可调用的指令
#[program]
pub mod blueshift_anchor_vault {
    use super::*;  // 导入父模块的所有内容

    // ============ 存款函数（deposit）============
    // 功能：用户向金库（vault）存入 SOL（Solana 的原生代币）
    // 参数：
    //   - ctx: 上下文，包含所有需要的账户信息
    //   - amount: 存款金额（单位：lamports，1 SOL = 10^9 lamports）
    // 返回：Result<()> 表示成功或失败
    pub fn deposit(ctx: Context<VaultAction>, amount: u64) -> Result<()> {
        // ============ 验证 1：检查金库是否为空 ============
        // 确保金库之前没有存过钱（lamports() 返回账户余额）
        // 如果余额不为 0，则抛出 VaultAlreadyExists 错误
        require_eq!(ctx.accounts.vault.lamports(), 0, VaultError::VaultAlreadyExists);

        // ============ 验证 2：检查存款金额是否足够 ============
        // Solana 有租金机制：账户需要保持最低余额才能存活
        // minimum_balance(0) 返回 0 字节账户的最小免租金余额（约 0.00089 SOL）
        // 存款金额必须大于这个值
        require_gt!(amount, Rent::get()?.minimum_balance(0), VaultError::InvalidAmount);

        // ============ 执行转账：从用户转到金库 ============
        // 使用 CPI (Cross-Program Invocation，跨程序调用) 调用系统程序的转账功能
        transfer(
            CpiContext::new(
                ctx.accounts.system_program.to_account_info(),  // 调用的程序：系统程序
                Transfer {
                    from: ctx.accounts.signer.to_account_info(),  // 从：签名者（用户）账户
                    to: ctx.accounts.vault.to_account_info(),     // 到：金库账户
                },
            ),
            amount,  // 转账金额
        )?;  // ? 运算符：如果转账失败，则返回错误

        Ok(())  // 返回成功
    }

    // ============ 取款函数（withdraw）============
    // 功能：用户从金库中取出所有的 SOL
    // 参数：
    //   - ctx: 上下文，包含所有需要的账户信息
    // 返回：Result<()> 表示成功或失败
    pub fn withdraw(ctx: Context<VaultAction>) -> Result<()> {
        // ============ 验证：检查金库是否有余额 ============
        // 确保金库里有钱可以取（余额不为 0）
        // 如果余额为 0，则抛出 InvalidAmount 错误
        require_neq!(ctx.accounts.vault.lamports(), 0, VaultError::InvalidAmount);

        // ============ 创建 PDA 签名种子 ============
        // PDA (Program Derived Address) = 程序派生地址
        // 金库账户是一个 PDA，由程序代码控制（而不是私钥控制）
        // 要让程序代表 PDA 签名，需要提供正确的种子（seeds）

        let signer_key = ctx.accounts.signer.key();  // 获取用户的公钥
        let signer_seeds = &[
            b"vault",              // 种子 1：字符串 "vault"（字节数组）
            signer_key.as_ref(),   // 种子 2：用户公钥（确保每个用户有独立的金库）
            &[ctx.bumps.vault]     // 种子 3：bump（确保地址不在椭圆曲线上，这是 PDA 的特性）
        ];
        // 这三个种子组合起来，可以唯一确定这个用户的金库地址

        // ============ 执行转账：从金库转回用户 ============
        // 使用 CPI with signer（带签名者的跨程序调用）
        // 因为金库是 PDA，需要程序代表它签名
        transfer(
            CpiContext::new_with_signer(
                ctx.accounts.system_program.to_account_info(),  // 调用的程序：系统程序
                Transfer {
                    from: ctx.accounts.vault.to_account_info(),    // 从：金库账户（PDA）
                    to: ctx.accounts.signer.to_account_info(),     // 到：用户账户
                },
                &[&signer_seeds[..]]  // PDA 签名种子：证明程序有权代表金库签名
            ),
            ctx.accounts.vault.lamports()  // 转账金额：金库的全部余额
        )?;  // ? 运算符：如果转账失败，则返回错误

        Ok(())  // 返回成功
    }
}

// ============ 账户验证结构体 ============
// #[derive(Accounts)] 宏会自动生成账户验证逻辑
// 这个结构体定义了 deposit 和 withdraw 函数需要的所有账户
#[derive(Accounts)]
pub struct VaultAction<'info> {
    // ============ 账户 1：签名者（用户）============
    // #[account(mut)] 表示这个账户是可变的（余额会变化）
    // Signer 类型表示这个账户必须对交易签名（证明是本人操作）
    #[account(mut)]
    pub signer: Signer<'info>,

    // ============ 账户 2：金库（PDA）============
    // #[account(...)] 宏定义了金库账户的各种约束
    #[account(
        mut,  // 可变：金库余额会变化

        // seeds: PDA 的派生种子
        // 由 "vault" 字符串 + 用户公钥组成
        // 这确保每个用户都有自己独立的金库地址
        seeds = [b"vault", signer.key().as_ref()],

        // bump: PDA 的 bump 值
        // Anchor 会自动计算并验证 bump，确保地址有效
        // bump 是一个 0-255 的值，用于确保派生的地址不在椭圆曲线上
        bump,
    )]
    pub vault: SystemAccount<'info>,  // SystemAccount 表示这是一个普通的系统账户

    // ============ 账户 3：系统程序 ============
    // Program<'info, System> 表示这是系统程序的引用
    // 系统程序用于执行转账、创建账户等基础操作
    pub system_program: Program<'info, System>,
}

// ============ 自定义错误枚举 ============
// #[error_code] 宏将这个枚举转换为 Anchor 的错误类型
// 每个错误都会被分配一个唯一的错误代码
#[error_code]
pub enum VaultError {
    // ============ 错误 1：金库已存在 ============
    // 当用户尝试向一个已有余额的金库存款时抛出
    // 错误信息："Vault already exists"
    #[msg("Vault already exists")]
    VaultAlreadyExists,

    // ============ 错误 2：金额无效 ============
    // 使用场景：
    //   1. 存款时：金额小于或等于最小免租金余额
    //   2. 取款时：金库余额为 0（没有钱可取）
    // 错误信息："Invalid amount"
    #[msg("Invalid amount")]
    InvalidAmount,
}
