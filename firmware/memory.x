MEMORY
{
  /* NOTE 1 K = 1 KiBi = 1024 bytes */
  FLASH                             : ORIGIN = 0x08000000, LENGTH = 96K
  /* FLASH                             : ORIGIN = 0x08010000, LENGTH = 64K */
  RAM                         (rwx) : ORIGIN = 0x20000000, LENGTH = 20472 /* 20K - 8 */
  BACKUP_RAM                  (rw)  : ORIGIN = 0x20004ff8, LENGTH = 8
}

SECTIONS
{
    .backup_ram (NOLOAD):
    {
        *(.backup_ram)
    } > BACKUP_RAM
}
