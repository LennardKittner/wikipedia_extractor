//! # Wikipedia Extractor
//! A tool and library crate for parsing Wikipedia XML dumps.
//!
//! ## Building
//! ```sh
//! cargo build --release
//! ```
//!
//! ## Usage Bin
//! ```text
//! Extract articles from a Wikipedia dump
//!
//! Usage: wiki_extractor [OPTIONS] --path <PATH> --output-path <OUTPUT_PATH> --output-format <OUTPUT_FORMAT>
//!
//! Options:
//!   -p, --path <PATH>
//!           Path to the xml or xml.bz2 file containing the dump
//!   -n, --number-of-articles <NUMBER_OF_ARTICLES>
//!           Number of articles to extract. -1 will extract all articles [default: -1]
//!   -o, --output-path <OUTPUT_PATH>
//!           Where the output should be written to
//!               files: Writes all files to the output_path directory
//!               single-file-with-index: Generates two files <output_path>.txt and <output_path>.csv
//!       --output-format <OUTPUT_FORMAT>
//!           Specify the format of the output:
//!               files: Generates one file per article
//!               single-file-with-index: Generates a single files containing all article texts and a CSV file.
//!                                       Every value in the CSV file represents the offset to an article. [possible values: files, single-file-with-index]
//!   -s, --stop-on-error
//!           Stop at the first article that fails to be written (e.g. file name too long). By default, such articles are skipped with a warning, and a summary of the failures, grouped by type, is printed at the end
//!   -h, --help
//!           Print help
//!   -V, --version
//!           Print version
//! ```
//!
//! ### Example
//! Generate `out.txt` and `out.csv` for the first 1000 articles
//! ```sh
//! cargo run --release -- -p ./wiki.xml.bz2 -n 1000 -o ./out --output-format=single-file-with-index
//! ```
//!
//! Generate one file per article in `out/` for the first 1000 articles
//! ```sh
//! cargo run --release -- -p ./wiki.xml.bz2 -n 1000 -o ./out --output-format=files
//! ```
//!
//! Both `.xml` and `.xml.bz2` inputs are supported. Wikipedia distributes dumps as `.xml.bz2` files (e.g. `enwiki-latest-articles.xml.bz2`), which can be used directly without decompressing first.
//!
//! ## Usage Lib
//! ```rust,no_run
//! # use wiki_extractor::WikipediaIterator;
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! // Works with plain XML or bzip2-compressed XML
//! let article_iter = WikipediaIterator::new("./wiki.xml.bz2")?;
//! for article in article_iter {
//!   println!("title: {}\n content: {}", article.title, article.content);
//! }
//! # Ok(())
//! # }
//! ```
//!

#![warn(clippy::pedantic, clippy::nursery)]
use bzip2::read::MultiBzDecoder;
use std::io::{BufReader, Cursor, Read};
use std::{fs::File, io::Result};

use xml::reader::{EventReader, Events, XmlEvent};

/// An iterator over Wikipedia articles
pub struct WikipediaIterator {
    iter: Events<BufReader<Box<dyn Read>>>,
}

impl WikipediaIterator {
    /// Create a new iterator given the path to a Wikipedia XML dump.
    /// Accepts both plain `.xml` files and bzip2-compressed `.xml.bz2` files.
    ///
    /// # Errors
    /// This function will return an error if it cannot be opened or read correctly.
    pub fn new(path: &str) -> Result<Self> {
        Self::from_reader(File::open(path)?)
    }

    /// Create a new iterator from any reader over a Wikipedia XML dump.
    /// bzip2-compressed data is detected by its magic bytes (`BZh`).
    ///
    /// # Errors
    /// This function will return an error if it cannot be read correctly.
    pub fn from_reader<R: Read + 'static>(mut reader: R) -> Result<Self> {
        let mut magic = Vec::new();
        reader.by_ref().take(3).read_to_end(&mut magic)?;
        let is_bz2 = magic == b"BZh";
        let reader = Cursor::new(magic).chain(reader);
        let reader: Box<dyn Read> = if is_bz2 {
            Box::new(MultiBzDecoder::new(reader))
        } else {
            Box::new(reader)
        };
        let parser = EventReader::new(BufReader::new(reader));
        let iter = parser.into_iter();

        Ok(Self { iter })
    }
}

/// A Wikipedia article
pub struct WikipediaArticle {
    /// the title of the article
    pub title: String,
    /// the content of the article
    pub content: String,
}

impl Iterator for WikipediaIterator {
    type Item = WikipediaArticle;

    /// get the next article
    fn next(&mut self) -> Option<Self::Item> {
        let mut current_element_name = String::new();
        let mut article = None;
        for e in &mut self.iter {
            match e {
                Ok(XmlEvent::StartElement { name, .. }) => {
                    current_element_name =
                        name.to_string().split('}').next_back()?.trim().to_string();
                }
                Ok(XmlEvent::Characters(text)) => {
                    if current_element_name == "title" {
                        let title = text.trim().replace(' ', "_").replace('/', "__");
                        article = Some(WikipediaArticle {
                            title,
                            content: String::new(),
                        });
                    } else if current_element_name == "text" {
                        let text = text.trim();
                        if let Some(article) = &mut article {
                            article.content = text.to_string();
                        }
                        return article.take();
                    }
                }
                Err(e) => {
                    eprintln!("Error: {e}");
                    break;
                }
                _ => {}
            }
        }
        None
    }
}
