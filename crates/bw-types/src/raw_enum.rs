/// An enum of game values, with the numbers the game's files and scripts use.
#[macro_export]
macro_rules! raw_enum {
    ($(#[$meta:meta])* $name:ident { $first:ident = $first_n:literal, $($v:ident = $n:literal,)* }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
        pub enum $name {
            #[default]
            $first = $first_n,
            $($v = $n,)*
        }
        impl $name {
            /// The value for a number from a file, or None if the game has no such value.
            pub fn from_raw(v: i32) -> Option<$name> {
                match v {
                    $first_n => Some($name::$first),
                    $($n => Some($name::$v),)*
                    _ => None,
                }
            }
        }
    };
}
